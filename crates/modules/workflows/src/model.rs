//! What a tenant sets of a workflow. Nothing here reads the database.

use std::collections::BTreeSet;

use crm_kernel::culture::{Labels, Language};
use crm_kernel::{Error, Reason as Common, Result};
use crm_schemas::{MAX_OBJECT_KEY as MAX_LENGTH, is_key};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::Reason;

/// Steps, and what leads from one to another. The first step is where it starts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WorkflowDefinition")]
pub struct Definition {
    /// A record can follow it several times at once. Not unless someone asks for it.
    #[serde(default)]
    pub multiple: bool,
    pub starts: Vec<Start>,
    pub steps: Vec<Step>,
}

/// One is enough.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WorkflowStart")]
pub struct Start {
    /// E.g. `account.created`.
    pub event: String,
    /// Key of the guard that the record must meet.
    #[serde(default)]
    pub guard: Option<String>,
    /// What must have changed, when the event tells that the record changed. Without
    /// any, all that changes counts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub change: Option<Change>,
}

/// A field that goes from a value to another. Among several values, the first one goes
/// away and the second one comes. Without one of them, any will do.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WorkflowChange")]
pub struct Change {
    /// Key of an information of the record, as in the guards.
    pub field: String,
    #[serde(default)]
    pub from: Option<Value>,
    #[serde(default)]
    pub to: Option<Value>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WorkflowStep")]
pub struct Step {
    /// Among those of the workflow. The same one from a version to the next has the
    /// same key.
    pub key: String,
    pub labels: Labels,
    /// Keys of the fields of the record that are filled in at this step.
    #[serde(default)]
    pub fields: Vec<String>,
    /// What is done on entering it, in this order.
    #[serde(default)]
    #[ts(skip)]
    pub actions: Vec<Action>,
    /// What leads out of it. Without any, it is an end.
    pub transitions: Vec<Transition>,
}

/// There is none so far: a definition always says that its steps do nothing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {}

/// Either an event or a button.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WorkflowTransition")]
pub struct Transition {
    #[serde(default)]
    pub event: Option<String>,
    #[serde(default)]
    pub button: Option<Button>,
    /// Key of the guard that the record must meet.
    #[serde(default)]
    pub guard: Option<String>,
    /// The same as for a start. None with a button.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub change: Option<Change>,
    /// What people read as long as it does not.
    #[serde(default)]
    pub otherwise: Option<Labels>,
    /// Key of the step that it leads to.
    pub to: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WorkflowButton")]
pub struct Button {
    pub labels: Labels,
    /// Asks « Are you sure? » first.
    #[serde(default)]
    pub confirm: bool,
}

impl Definition {
    /// Cleans the names up, and refuses what could never work. The fields are told
    /// from the definition.
    pub fn validated(mut self, reference: Language) -> Result<Self> {
        if self.starts.is_empty() {
            return Err(Error::invalid(Reason::StartMissing).on("starts"));
        }
        for (place, start) in self.starts.iter_mut().enumerate() {
            if start.event.is_empty() {
                return Err(Error::invalid(Common::Required).on(format!("starts[{place}].event")));
            }
            if let Some(change) = &mut start.change {
                change.validate(&format!("starts[{place}].change"))?;
            }
        }
        if self.steps.is_empty() {
            return Err(Error::invalid(Reason::StepMissing).on("steps"));
        }
        let mut keys: Vec<String> = Vec::new();
        for (place, step) in self.steps.iter_mut().enumerate() {
            let path = format!("steps[{place}]");
            check_key(&step.key).map_err(|error| error.on(format!("{path}.key")))?;
            if keys.contains(&step.key) {
                let key = step.key.clone();
                let refused = Error::conflict(Reason::StepKeyTaken { key });
                return Err(refused.on(format!("{path}.key")));
            }
            keys.push(step.key.clone());
            let labels = std::mem::take(&mut step.labels);
            step.labels = labels.validated(&format!("{path}.labels"), reference)?;
            let mut known = BTreeSet::new();
            step.fields.retain(|field| known.insert(field.clone()));
        }
        for (place, step) in self.steps.iter_mut().enumerate() {
            for (rank, transition) in step.transitions.iter_mut().enumerate() {
                let path = format!("steps[{place}].transitions[{rank}]");
                transition.validate(&path, reference)?;
                if transition.to == step.key || !keys.contains(&transition.to) {
                    let refused = Error::invalid(Reason::NoSuchStep);
                    return Err(refused.on(format!("{path}.to")));
                }
            }
        }
        let reached = self.reached();
        let lost = self
            .steps
            .iter()
            .position(|step| !reached.contains(step.key.as_str()));
        if let Some(place) = lost {
            let name = self.steps[place].labels.clone();
            let refused = Error::invalid(Reason::StepOutOfReach { name });
            return Err(refused.on(format!("steps[{place}]")));
        }
        Ok(self)
    }

    /// Keys of the steps that something leads to, from the first one.
    fn reached(&self) -> BTreeSet<&str> {
        let mut reached = BTreeSet::new();
        let mut next: Vec<_> = self
            .steps
            .first()
            .map(|step| step.key.as_str())
            .into_iter()
            .collect();
        while let Some(key) = next.pop() {
            if reached.insert(key) {
                let step = self.step(key).into_iter();
                next.extend(
                    step.flat_map(|step| &step.transitions)
                        .map(|one| one.to.as_str()),
                );
            }
        }
        reached
    }

    pub fn step(&self, key: &str) -> Option<&Step> {
        self.steps.iter().find(|step| step.key == key)
    }

    /// Every guard, with where it is.
    pub fn guards(&self) -> impl Iterator<Item = (String, &str)> {
        let starts = self.starts.iter().enumerate();
        let starts = starts.filter_map(|(place, start)| {
            Some((format!("starts[{place}].guard"), start.guard.as_deref()?))
        });
        starts.chain(self.transitions().filter_map(|(path, transition)| {
            Some((format!("{path}.guard"), transition.guard.as_deref()?))
        }))
    }

    /// Every event, with where it is.
    pub fn events(&self) -> impl Iterator<Item = (String, &str)> {
        let starts = self.starts.iter().enumerate();
        let starts =
            starts.map(|(place, start)| (format!("starts[{place}].event"), start.event.as_str()));
        starts.chain(self.transitions().filter_map(|(path, transition)| {
            Some((format!("{path}.event"), transition.event.as_deref()?))
        }))
    }

    /// Every change that something waits for, with where it is and the event.
    pub fn changes(&self) -> impl Iterator<Item = (String, &str, &Change)> {
        let starts = self.starts.iter().enumerate();
        let starts = starts.filter_map(|(place, start)| {
            let change = start.change.as_ref()?;
            Some((
                format!("starts[{place}].change"),
                start.event.as_str(),
                change,
            ))
        });
        starts.chain(self.transitions().filter_map(|(path, transition)| {
            let event = transition.event.as_deref()?;
            Some((format!("{path}.change"), event, transition.change.as_ref()?))
        }))
    }

    /// Every field that it relies on: those of its steps, then those whose change it
    /// waits for.
    pub fn information(&self) -> impl Iterator<Item = &str> {
        let steps = self.fields().map(|(_, field)| field);
        steps.chain(self.changes().map(|(.., change)| change.field.as_str()))
    }

    /// Every field of a step, with where it is.
    pub fn fields(&self) -> impl Iterator<Item = (String, &str)> {
        self.steps.iter().enumerate().flat_map(|(place, step)| {
            let fields = step.fields.iter().enumerate();
            fields.map(move |(rank, key)| (format!("steps[{place}].fields[{rank}]"), key.as_str()))
        })
    }

    fn transitions(&self) -> impl Iterator<Item = (String, &Transition)> {
        self.steps.iter().enumerate().flat_map(|(place, step)| {
            let transitions = step.transitions.iter().enumerate();
            transitions.map(move |(rank, one)| (format!("steps[{place}].transitions[{rank}]"), one))
        })
    }
}

impl Change {
    fn validate(&mut self, path: &str) -> Result<()> {
        if self.field.is_empty() {
            return Err(Error::invalid(Common::Required).on(format!("{path}.field")));
        }
        for value in [&mut self.from, &mut self.to] {
            if let Some(Value::String(text)) = value {
                *text = text.trim().to_owned();
            }
            *value = value.take().filter(|one| !one.is_null() && *one != "");
        }
        if self.from.is_some() && self.from == self.to {
            return Err(Error::invalid(Reason::SameValue).on(format!("{path}.to")));
        }
        Ok(())
    }
}

impl Transition {
    fn validate(&mut self, path: &str, reference: Language) -> Result<()> {
        if self.event.as_deref() == Some("") {
            self.event = None;
        }
        match (&self.event, &mut self.button) {
            (Some(_), None) => {}
            (None, Some(button)) => {
                let labels = std::mem::take(&mut button.labels);
                button.labels = labels.validated(&format!("{path}.button.labels"), reference)?;
            }
            _ => {
                let refused = Error::invalid(Reason::TriggerMissing);
                return Err(refused.on(format!("{path}.event")));
            }
        }
        match &mut self.change {
            Some(_) if self.button.is_some() => self.change = None,
            Some(change) => change.validate(&format!("{path}.change"))?,
            None => {}
        }
        if self.guard.is_none() {
            self.otherwise = None;
            return Ok(());
        }
        // People wonder why a button does nothing. Nobody waits for an event.
        let otherwise = self.otherwise.take();
        let typed = otherwise
            .as_ref()
            .is_some_and(|one| one.iter().any(|(_, text)| !text.trim().is_empty()));
        if self.button.is_some() || typed {
            let labels = otherwise.unwrap_or_default();
            self.otherwise = Some(labels.validated(&format!("{path}.otherwise"), reference)?);
        }
        Ok(())
    }
}

/// For the key of a workflow, and that of a step.
pub fn check_key(key: &str) -> Result<()> {
    if key.is_empty() {
        Err(Error::invalid(Common::Required))
    } else if key.len() > MAX_LENGTH {
        Err(Error::invalid(Common::TooLong { max: MAX_LENGTH }))
    } else if !is_key(key) || !key.starts_with(|c: char| c.is_ascii_lowercase()) {
        Err(Error::invalid(crm_schemas::Reason::KeyFormat))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn workflow() -> Value {
        json!({
            "starts": [{ "event": "account.created" }],
            "steps": [
                { "key": "to_prepare", "labels": { "fr": " À préparer " }, "transitions": [
                    { "button": { "labels": { "fr": "Lancer" } }, "to": "running" },
                ] },
                { "key": "running", "labels": { "fr": "En cours" }, "transitions": [
                    { "event": "account.updated", "guard": "client", "to": "closed" },
                ] },
                { "key": "closed", "labels": { "fr": "Clôturé" }, "transitions": [] },
            ],
        })
    }

    fn validated(definition: Value) -> Result<Definition> {
        let definition: Definition = serde_json::from_value(definition).unwrap();
        definition.validated(Language::Fr)
    }

    #[track_caller]
    fn assert_refused(change: impl Fn(&mut Value), field: &str, reason: &str) {
        let mut definition = workflow();
        change(&mut definition);
        let refused = format!("{:?}", validated(definition).unwrap_err());
        assert!(refused.contains(&format!("Some(\"{field}\")")), "{refused}");
        assert!(
            refused.contains(&format!("String(\"{reason}\")")),
            "{refused}"
        );
    }

    #[test]
    fn a_sound_one_is_cleaned_up() {
        let definition = validated(workflow()).unwrap();
        assert_eq!(
            definition.steps[0].labels.get(Language::Fr),
            Some("À préparer")
        );
        assert!(!definition.multiple);
        let button = definition.steps[0].transitions[0].button.as_ref().unwrap();
        assert!(!button.confirm);
        assert_eq!(definition.guards().count(), 1);
        assert_eq!(definition.events().count(), 2);
    }

    #[test]
    fn it_tells_where_it_cannot_work() {
        assert_refused(|w| w["starts"] = json!([]), "starts", "start_missing");
        assert_refused(|w| w["steps"] = json!([]), "steps", "step_missing");
        assert_refused(
            |w| w["steps"][1]["key"] = "".into(),
            "steps[1].key",
            "required",
        );
        assert_refused(
            |w| w["steps"][1]["key"] = "En cours".into(),
            "steps[1].key",
            "key_format",
        );
        assert_refused(
            |w| w["steps"][1]["key"] = "to_prepare".into(),
            "steps[1].key",
            "step_key_taken",
        );
        assert_refused(
            |w| w["steps"][0]["transitions"][0] = json!({ "to": "running" }),
            "steps[0].transitions[0].event",
            "trigger_missing",
        );
        assert_refused(
            |w| w["steps"][0]["transitions"][0]["event"] = "account.updated".into(),
            "steps[0].transitions[0].event",
            "trigger_missing",
        );
        for to in ["to_prepare", "nowhere"] {
            assert_refused(
                |w| w["steps"][0]["transitions"][0]["to"] = to.into(),
                "steps[0].transitions[0].to",
                "no_such_step",
            );
        }
        assert_refused(
            |w| w["steps"][1]["transitions"] = json!([]),
            "steps[2]",
            "step_out_of_reach",
        );
        assert_refused(
            |w| w["steps"][0]["transitions"][0]["guard"] = "client".into(),
            "steps[0].transitions[0].otherwise.fr",
            "required",
        );
    }

    #[test]
    fn a_change_is_cleaned_up() {
        let with = |change: Value| {
            let mut definition = workflow();
            definition["starts"][0] = json!({ "event": "account.updated", "change": change });
            definition
        };
        let change = json!({ "field": "status", "from": " ", "to": " customer " });
        let definition = validated(with(change)).unwrap();
        let change = definition.starts[0].change.as_ref().unwrap();
        assert_eq!(change.from, None);
        assert_eq!(change.to, Some("customer".into()));
        assert_eq!(definition.changes().count(), 1);
        assert_eq!(definition.information().collect::<Vec<_>>(), ["status"]);

        let change = json!({ "field": "status", "from": "customer", "to": "customer" });
        assert_refused(
            |w| *w = with(change.clone()),
            "starts[0].change.to",
            "same_value",
        );
        assert_refused(
            |w| *w = with(json!({ "field": "" })),
            "starts[0].change.field",
            "required",
        );
        // Versions made before there was any are still the same.
        let without = serde_json::to_value(validated(workflow()).unwrap()).unwrap();
        assert!(without["starts"][0].get("change").is_none());
    }

    #[test]
    fn two_steps_that_only_lead_to_one_another_are_out_of_reach() {
        assert_refused(
            |w| {
                let button = json!({ "labels": { "fr": "Aller" } });
                let lost = |key: &str, to: &str| {
                    json!({ "key": key, "labels": { "fr": key },
                            "transitions": [{ "button": button, "to": to }] })
                };
                let steps = w["steps"].as_array_mut().unwrap();
                steps.push(lost("one", "two"));
                steps.push(lost("two", "one"));
            },
            "steps[3]",
            "step_out_of_reach",
        );
    }
}
