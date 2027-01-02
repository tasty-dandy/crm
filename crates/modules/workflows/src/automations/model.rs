//! What a tenant sets of an automation. Nothing here reads the database.

use std::collections::{BTreeMap, BTreeSet};

use crm_filling::texts::holes;
use crm_kernel::{Error, Reason as Common, Result};
use crm_presets::Fills;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::Reason;
use crate::composing::{Origin, origin};
use crate::model::{Action, Button, Definition, Maker, Moment, Start, Step, Transition};
use crate::results::RESULT;
use crate::wrongs::Wrongs;

/// Most times that a way back can be taken.
pub const MOST_RETURNS: u32 = 100;

/// Boxes, and what leads from one to another. The first box is where it starts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "AutomationDefinition")]
pub struct Automation {
    /// Any of these starts it. Without any, only another automation can.
    #[serde(default)]
    pub starts: Vec<Start>,
    pub boxes: Vec<Box>,
}

/// The call of a service, and what comes next.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "AutomationBox")]
pub struct Box {
    /// Among those of the automation. The same one from a version to the next has the same
    /// key: the others name the record that it makes so.
    pub key: String,
    /// Full name of the service: `crm:create_record`.
    pub service: String,
    /// What the service has to know first: the type of record, for instance.
    #[serde(default)]
    pub context: BTreeMap<String, String>,
    /// Only for one that adds a record: uses the one that is the same for a duplicate rule, if
    /// there is one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub find_first: bool,
    /// By key of the field of the service. The others stay empty.
    #[serde(default)]
    pub values: Fills,
    /// Where it goes as soon as the service is called, without waiting for its answer.
    #[serde(default)]
    pub started: Option<Way>,
    #[serde(default)]
    pub succeeded: Option<Way>,
    #[serde(default)]
    pub failed: Option<Way>,
}

/// How the call of a service can lead to another box. Without a way, it ends there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Outcome {
    Started,
    Succeeded,
    Failed,
}

impl Outcome {
    pub const ALL: [Self; 3] = [Self::Started, Self::Succeeded, Self::Failed];

    /// Its name among the settings of a box.
    pub fn name(self) -> &'static str {
        match self {
            Self::Started => "started",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "AutomationWay")]
pub struct Way {
    /// Key of the box.
    pub to: String,
    /// Only for one that goes back: a box is never done again without end.
    #[serde(default)]
    pub limit: Option<Limit>,
}

/// Both are always there once it is saved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "AutomationLimit")]
pub struct Limit {
    /// How many times this way can be taken, each time that the automation runs.
    #[serde(default)]
    pub max: Option<u32>,
    /// What comes next once it was.
    #[serde(default)]
    pub exit: Option<Next>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "AutomationNext")]
pub enum Next {
    End,
    /// Key of the box.
    Box(String),
}

impl Way {
    /// At once, or after the last time.
    pub fn leads_to(&self, key: &str) -> bool {
        self.to == key || self.limit.as_ref().and_then(Limit::exit_box) == Some(key)
    }
}

impl Limit {
    fn exit_box(&self) -> Option<&str> {
        match &self.exit {
            Some(Next::Box(key)) => Some(key),
            _ => None,
        }
    }
}

impl Box {
    pub fn way(&self, outcome: Outcome) -> Option<&Way> {
        match outcome {
            Outcome::Started => self.started.as_ref(),
            Outcome::Succeeded => self.succeeded.as_ref(),
            Outcome::Failed => self.failed.as_ref(),
        }
    }

    pub fn set_way(&mut self, outcome: Outcome, way: Option<Way>) {
        match outcome {
            Outcome::Started => self.started = way,
            Outcome::Succeeded => self.succeeded = way,
            Outcome::Failed => self.failed = way,
        }
    }

    fn way_mut(&mut self, outcome: Outcome) -> Option<&mut Way> {
        match outcome {
            Outcome::Started => self.started.as_mut(),
            Outcome::Succeeded => self.succeeded.as_mut(),
            Outcome::Failed => self.failed.as_mut(),
        }
    }

    fn ways(&self) -> impl Iterator<Item = (Outcome, &Way)> {
        let all = Outcome::ALL.into_iter();
        all.filter_map(|outcome| Some((outcome, self.way(outcome)?)))
    }

    /// The boxes that something can lead to from this one.
    fn next(&self) -> impl Iterator<Item = &str> {
        self.ways().flat_map(|(_, way)| {
            let exit = way.limit.as_ref().and_then(Limit::exit_box);
            [way.to.as_str()].into_iter().chain(exit)
        })
    }
}

/// What can be taken any number of times, with where it is: a way without limit, or the
/// exit of one that has a limit.
struct Free<'a> {
    path: String,
    to: &'a str,
    is_exit: bool,
}

impl Automation {
    /// Cleans it up, and refuses what could never work. The fields are told from the
    /// definition.
    pub fn validated(self) -> Result<Self> {
        let mut wrong = Wrongs::default();
        let cleaned = self.cleaned(&mut wrong);
        wrong.first()?;
        Ok(cleaned)
    }

    /// The same, with all that is refused.
    pub fn cleaned(mut self, wrong: &mut Wrongs) -> Self {
        for (place, start) in self.starts.iter_mut().enumerate() {
            start.clean(&format!("starts[{place}]"), wrong);
        }
        if self.boxes.is_empty() {
            wrong.add(Error::invalid(Reason::BoxMissing).on("boxes"));
            return self;
        }
        let mut keys = BTreeSet::new();
        for (place, one) in self.boxes.iter_mut().enumerate() {
            let path = format!("boxes[{place}]");
            let mut action = one.action();
            action.clean(&path, Moment::Enter, wrong);
            one.values = action.values;
            if let Err(error) = check_facts(one) {
                wrong.add(error.within(&path));
            }
            if !keys.insert(one.key.clone()) {
                let key = one.key.clone();
                let refused = Error::conflict(Reason::BoxKeyTaken { key });
                wrong.add(refused.on(format!("{path}.key")));
            }
        }
        let is_linked = self.check_ways(&keys, wrong);
        self.drop_useless_limits();
        self.check_returns(wrong);
        // Once all the arrows lead somewhere.
        if is_linked {
            self.check_reached(wrong);
        }
        self.check_made(wrong);
        self
    }

    /// Every way leads to a box that is there.
    fn check_ways(&self, keys: &BTreeSet<String>, wrong: &mut Wrongs) -> bool {
        let mut is_linked = true;
        for (place, one) in self.boxes.iter().enumerate() {
            for (outcome, way) in one.ways() {
                let path = format!("boxes[{place}].{}", outcome.name());
                let mut lost = |at: &str| {
                    is_linked = false;
                    wrong.add(Error::invalid(Reason::NoSuchBox).on(format!("{path}.{at}")));
                };
                if !keys.contains(&way.to) {
                    lost("to");
                }
                let exit = way.limit.as_ref().and_then(Limit::exit_box);
                if exit.is_some_and(|key| !keys.contains(key)) {
                    lost("limit.exit");
                }
            }
        }
        is_linked
    }

    /// A way that never goes back is taken once at most: what is said of the next times
    /// means nothing, and what it would lead to is not reached.
    fn drop_useless_limits(&mut self) {
        let useless: Vec<_> = self
            .boxes
            .iter()
            .enumerate()
            .flat_map(|(place, one)| one.ways().map(move |(outcome, way)| (place, outcome, way)))
            .filter(|(place, _, way)| {
                way.limit.is_some()
                    && !self
                        .reached_from(&way.to)
                        .contains(&*self.boxes[*place].key)
            })
            .map(|(place, outcome, _)| (place, outcome))
            .collect();
        for (place, outcome) in useless {
            if let Some(way) = self.boxes[place].way_mut(outcome) {
                way.limit = None;
            }
        }
    }

    /// Nothing goes round without end: each way back has a limit, and what comes after it.
    fn check_returns(&self, wrong: &mut Wrongs) {
        for (place, one) in self.boxes.iter().enumerate() {
            for (outcome, way) in one.ways() {
                let Some(limit) = &way.limit else { continue };
                let path = format!("boxes[{place}].{}.limit", outcome.name());
                match limit.max {
                    None => {
                        wrong.add(Error::invalid(Common::Required).on(format!("{path}.max")));
                    }
                    Some(max) if !(1..=MOST_RETURNS).contains(&max) => {
                        let (min, max) = (1, MOST_RETURNS.into());
                        let refused = Error::invalid(Common::OutOfRange { min, max });
                        wrong.add(refused.on(format!("{path}.max")));
                    }
                    Some(_) => {}
                }
                if limit.exit.is_none() {
                    wrong.add(Error::invalid(Common::Required).on(format!("{path}.exit")));
                }
            }
        }
        let (mut done, mut backs) = (BTreeSet::new(), Vec::new());
        for one in &self.boxes {
            self.free_returns(&one.key, &mut Vec::new(), (&mut done, &mut backs));
        }
        for back in backs {
            let reason = match back.is_exit {
                true => Reason::ExitReturns,
                false => Reason::ReturnWithoutLimit,
            };
            wrong.add(Error::invalid(reason).on(back.path));
        }
    }

    /// All that goes back to a box of `on`, from this one, any number of times.
    fn free_returns<'a>(
        &'a self,
        key: &'a str,
        on: &mut Vec<&'a str>,
        (done, backs): (&mut BTreeSet<&'a str>, &mut Vec<Free<'a>>),
    ) {
        if !done.insert(key) {
            return;
        }
        on.push(key);
        for free in self.free(key) {
            match on.contains(&free.to) {
                true => backs.push(free),
                false => self.free_returns(free.to, on, (&mut *done, &mut *backs)),
            }
        }
        on.pop();
    }

    fn free(&self, key: &str) -> Vec<Free<'_>> {
        let Some(place) = self.boxes.iter().position(|one| one.key == key) else {
            return Vec::new();
        };
        let ways = self.boxes[place].ways();
        let free = ways.filter_map(|(outcome, way)| {
            let path = format!("boxes[{place}].{}.limit", outcome.name());
            match &way.limit {
                None => Some(Free {
                    path,
                    to: &way.to,
                    is_exit: false,
                }),
                Some(limit) => Some(Free {
                    path: format!("{path}.exit"),
                    to: limit.exit_box()?,
                    is_exit: true,
                }),
            }
        });
        free.collect()
    }

    fn check_reached(&self, wrong: &mut Wrongs) {
        let Some(first) = self.boxes.first() else {
            return;
        };
        let reached = self.reached_from(&first.key);
        for (place, one) in self.boxes.iter().enumerate() {
            if !reached.contains(one.key.as_str()) {
                let key = one.key.clone();
                let refused = Error::invalid(Reason::BoxOutOfReach { key });
                wrong.add(refused.on(format!("boxes[{place}]")));
            }
        }
    }

    /// No box uses the record of one that is only done after it. That it may not have been
    /// done at all is told on the screen, and refused by nobody.
    fn check_made(&self, wrong: &mut Wrongs) {
        let steps = self.as_steps();
        for (path, spot, action) in steps.actions() {
            for key in action.values.keys() {
                let mut alone = action.clone();
                alone.values.retain(|other, _| other == key);
                let mut made = alone
                    .sources()
                    .filter_map(|(at, _)| at.strip_prefix("made.").or(at.strip_prefix(RESULT)));
                let after = made.find(|made| {
                    let both = [steps.maker(made, spot), steps.computer(made, spot)];
                    both.contains(&Some(Maker::After))
                });
                let of = after.and_then(|made| self.boxes.iter().position(|one| one.key == made));
                if let Some(place) = of {
                    let refused = Error::invalid(Reason::BoxDoneAfter { rank: place + 1 });
                    wrong.add(refused.on(path_of(&format!("{path}.values.{key}"))));
                }
            }
        }
    }

    /// The boxes whose failure leads to nothing.
    pub fn silent(&self) -> impl Iterator<Item = &Box> {
        self.boxes.iter().filter(|one| one.failed.is_none())
    }

    /// The boxes that use the result of another one, which may not have been done: one can
    /// come there without going through its success.
    pub fn unsure(&self) -> Vec<(&Box, &Box)> {
        let Some(first) = self.boxes.first() else {
            return Vec::new();
        };
        let mut all = Vec::new();
        for one in &self.boxes {
            let action = one.action();
            let made = action.sources().filter_map(|(at, _)| {
                let rest = at.strip_prefix("made.").or(at.strip_prefix(RESULT))?;
                Some(rest.split('.').next().unwrap_or(rest).to_owned())
            });
            for key in made.collect::<BTreeSet<_>>() {
                let mut without = self.clone();
                let Some(used) = without.boxes.iter_mut().find(|one| one.key == key) else {
                    continue;
                };
                used.succeeded = None;
                if without.reached_from(&first.key).contains(&*one.key) {
                    all.extend(self.find(&key).map(|used| (one, used)));
                }
            }
        }
        all
    }

    pub fn find(&self, key: &str) -> Option<&Box> {
        self.boxes.iter().find(|one| one.key == key)
    }

    /// Keys of this box, and of those that something leads to from there.
    fn reached_from<'a>(&'a self, key: &'a str) -> BTreeSet<&'a str> {
        let mut reached = BTreeSet::new();
        let mut next = vec![key];
        while let Some(key) = next.pop() {
            if reached.insert(key) {
                next.extend(self.find(key).into_iter().flat_map(Box::next));
            }
        }
        reached
    }

    /// The same as steps that call a service on entering, for all that looks at what a
    /// workflow uses: services, values, events, guards. It is never followed so: how it
    /// advances is told by [`super::engine`].
    pub fn as_steps(&self) -> Definition {
        let steps = self.boxes.iter().map(|one| Step {
            key: one.key.clone(),
            labels: crm_kernel::culture::Labels::default(),
            fields: Vec::new(),
            actions: vec![one.action()],
            exit_actions: Vec::new(),
            timed_actions: Vec::new(),
            transitions: one
                .next()
                .map(|to| Transition {
                    event: None,
                    button: Some(Button::default()),
                    guard: None,
                    change: None,
                    records: None,
                    follows: BTreeMap::new(),
                    matches: None,
                    otherwise: None,
                    to: to.to_owned(),
                })
                .collect(),
            expiration: None,
            normal: None,
        });
        Definition {
            multiple: true,
            starts: self.starts.clone(),
            steps: steps.collect(),
            remembers: true,
        }
    }
}

impl Box {
    pub fn action(&self) -> Action {
        Action {
            key: self.key.clone(),
            service: self.service.clone(),
            context: self.context.clone(),
            guard: None,
            after: None,
            find_first: self.find_first,
            values: self.values.clone(),
        }
    }
}

/// A box has no name and nothing leaves it: a text says nothing of it.
fn check_facts(one: &Box) -> Result<()> {
    for (key, fill) in &one.values {
        for (path, hole) in holes(fill) {
            if matches!(origin(&hole.source), Some(Origin::Step(_))) {
                let refused = Error::invalid(Reason::UnknownSource);
                return Err(refused.on(format!("values.{key}.{path}")));
            }
        }
    }
    Ok(())
}

/// Where something of [`Automation::as_steps`] is among the settings of the automation.
pub fn path_of(path: &str) -> String {
    path.replacen("steps[", "boxes[", 1)
        .replacen("].actions[0]", "]", 1)
}

#[cfg(test)]
pub mod tests {
    use serde_json::{Value, json};

    use super::*;

    /// The one of the mockup: a ticket, then a message that is sent again when it fails.
    pub fn welcome() -> Value {
        json!({
            "starts": [{ "event": "account.created", "guard": "client" }],
            "boxes": [
                { "key": "ticket", "service": "crm:create_record",
                  "context": { "object": "m_support.ticket" },
                  "succeeded": { "to": "message" }, "failed": { "to": "tell" } },
                { "key": "message", "service": "m_phone:send_sms",
                  "failed": { "to": "message", "limit": { "max": 3, "exit": { "box": "mark" } } } },
                { "key": "tell", "service": "m_phone:send_sms" },
                { "key": "mark", "service": "crm:fill_field" },
            ],
        })
    }

    pub fn read(automation: Value) -> Automation {
        serde_json::from_value(automation).unwrap()
    }

    #[track_caller]
    fn assert_refused(change: impl Fn(&mut Value), field: &str, reason: &str) {
        let mut automation = welcome();
        change(&mut automation);
        let refused = read(automation).validated().unwrap_err();
        assert_eq!(refused.field(), Some(field), "{refused:?}");
        let told = refused.reason().and_then(|told| told["reason"].as_str());
        assert_eq!(told, Some(reason), "{refused:?}");
    }

    #[test]
    fn a_sound_one_is_accepted_and_so_is_a_single_box_that_nothing_starts() {
        read(welcome()).validated().unwrap();
        let alone = json!({ "boxes": [{ "key": "one", "service": "crm:fill_field" }] });
        assert!(read(alone).validated().unwrap().starts.is_empty());
        assert_refused(|a| a["boxes"] = json!([]), "boxes", "box_missing");
        assert_refused(
            |a| a["boxes"][1]["key"] = "ticket".into(),
            "boxes[1].key",
            "box_key_taken",
        );
    }

    #[test]
    fn everything_wrong_is_told_at_once() {
        let mut automation = welcome();
        automation["boxes"][1]["failed"]["limit"] = Value::Null;
        automation["boxes"][2]["succeeded"] = json!({ "to": "ticket" });
        automation["boxes"][0]["service"] = "".into();
        let mut wrong = Wrongs::default();
        read(automation).cleaned(&mut wrong);
        let all = wrong.all();
        let fields: Vec<_> = all.iter().filter_map(Error::field).collect();
        for told in [
            "boxes[0].service",
            "boxes[1].failed.limit",
            "boxes[2].succeeded.limit",
            "boxes[3]",
        ] {
            assert!(fields.contains(&told), "{told} in {fields:?}");
        }
    }

    #[test]
    fn what_may_go_wrong_is_told_without_being_refused() {
        let mut automation = welcome();
        automation["boxes"][2]["values"] =
            json!({ "text": { "mode": "copy", "source": "made.ticket.fields.name" } });
        let automation = read(automation).validated().unwrap();
        let silent: Vec<_> = automation.silent().map(|one| &*one.key).collect();
        assert_eq!(silent, ["tell", "mark"]);
        let unsure = automation.unsure();
        let unsure: Vec<_> = unsure.iter().map(|(a, b)| (&*a.key, &*b.key)).collect();
        assert_eq!(unsure, [("tell", "ticket")]);
    }

    #[test]
    fn a_way_back_needs_a_number_and_what_comes_next() {
        let failed = "boxes[1].failed";
        assert_refused(
            |a| a["boxes"][1]["failed"]["limit"] = Value::Null,
            &format!("{failed}.limit"),
            "return_without_limit",
        );
        assert_refused(
            |a| a["boxes"][1]["failed"]["limit"]["max"] = Value::Null,
            &format!("{failed}.limit.max"),
            "required",
        );
        assert_refused(
            |a| a["boxes"][1]["failed"]["limit"]["exit"] = Value::Null,
            &format!("{failed}.limit.exit"),
            "required",
        );
        for max in [0, MOST_RETURNS + 1] {
            assert_refused(
                |a| a["boxes"][1]["failed"]["limit"]["max"] = max.into(),
                &format!("{failed}.limit.max"),
                "out_of_range",
            );
        }
        // The arrow that closes the round is the one that is told.
        assert_refused(
            |a| a["boxes"][3]["succeeded"] = json!({ "to": "ticket" }),
            "boxes[3].succeeded.limit",
            "return_without_limit",
        );
    }

    #[test]
    fn what_comes_after_the_last_return_never_goes_back() {
        assert_refused(
            |a| a["boxes"][1]["failed"]["limit"]["exit"] = json!({ "box": "ticket" }),
            "boxes[1].failed.limit.exit",
            "exit_returns",
        );
        assert_refused(
            |a| a["boxes"][1]["failed"]["limit"]["exit"] = json!({ "box": "message" }),
            "boxes[1].failed.limit.exit",
            "exit_returns",
        );
        // Unless that one has a limit too.
        let mut twice = welcome();
        twice["boxes"][3]["succeeded"] =
            json!({ "to": "ticket", "limit": { "max": 1, "exit": "end" } });
        read(twice).validated().unwrap();
    }

    #[test]
    fn a_limit_that_means_nothing_goes_away() {
        let mut automation = welcome();
        automation["boxes"][0]["succeeded"]["limit"] = json!({ "max": 2, "exit": "end" });
        let automation = read(automation).validated().unwrap();
        assert_eq!(automation.boxes[0].succeeded.as_ref().unwrap().limit, None);
        assert!(automation.boxes[1].failed.as_ref().unwrap().limit.is_some());
    }

    #[test]
    fn it_tells_the_box_that_nothing_leads_to_and_the_way_that_leads_nowhere() {
        assert_refused(
            |a| a["boxes"][0]["failed"] = Value::Null,
            "boxes[2]",
            "box_out_of_reach",
        );
        assert_refused(
            |a| a["boxes"][0]["failed"]["to"] = "gone".into(),
            "boxes[0].failed.to",
            "no_such_box",
        );
        assert_refused(
            |a| a["boxes"][1]["failed"]["limit"]["exit"] = json!({ "box": "gone" }),
            "boxes[1].failed.limit.exit",
            "no_such_box",
        );
        assert_refused(
            |a| a["boxes"][1]["service"] = "".into(),
            "boxes[1].service",
            "required",
        );
    }

    #[test]
    fn a_box_never_uses_the_record_of_one_that_comes_after() {
        let link = |key: &str| {
            let values = json!({ "record": { "mode": "link", "source": format!("made.{key}") } });
            move |a: &mut Value| a["boxes"][0]["values"] = values.clone()
        };
        assert_refused(link("ticket"), "boxes[0].values.record", "box_done_after");
        let mut later = welcome();
        later["boxes"][3]["values"] =
            json!({ "record": { "mode": "link", "source": "made.ticket" } });
        read(later).validated().unwrap();
    }

    #[test]
    fn only_an_event_of_the_company_says_which_record_to_follow() {
        let with = |event: &str| {
            let mut automation = welcome();
            let follows = json!({ "contact": "record.extended.main" });
            automation["starts"][0] = json!({ "event": event, "follows": follows });
            let kept = read(automation).validated().unwrap();
            // The same for all that looks at what a workflow uses.
            assert_eq!(kept.starts, kept.as_steps().starts);
            kept.starts[0].follows.len()
        };
        assert_eq!(with("event.signed"), 1);
        assert_eq!(with("account.created"), 0);
    }

    #[test]
    fn a_text_says_nothing_of_a_step() {
        let hole = json!([{ "hole": { "source": "step.name" } }]);
        assert_refused(
            |a| a["boxes"][1]["values"]["text"] = json!({ "mode": "text", "text": hole }),
            "boxes[1].values.text.text[0]",
            "unknown_source",
        );
    }

    #[test]
    fn what_is_told_of_its_steps_is_told_of_its_boxes() {
        assert_eq!(
            path_of("definition.steps[2].actions[0].values.name.text[1]"),
            "definition.boxes[2].values.name.text[1]"
        );
        assert_eq!(
            path_of("definition.starts[0].guard"),
            "definition.starts[0].guard"
        );
        let steps = read(welcome()).as_steps();
        // The record that a box makes is known where it leads to, not before.
        let mut actions = steps.actions();
        let (_, first, _) = actions.next().unwrap();
        let (_, second, _) = actions.next().unwrap();
        let made = steps.maker("ticket", second);
        assert_eq!(made, Some(Maker::Before("m_support.ticket")));
        assert_eq!(steps.maker("ticket", first), Some(Maker::After));
        // And the event that started it, everywhere.
        assert_eq!(
            steps.events_to(second).collect::<Vec<_>>(),
            ["account.created"]
        );
    }
}
