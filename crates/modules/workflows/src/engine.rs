//! What moves a record from a step to another: the `urban-workflow` engine. It is
//! given a workflow and where the record is, and says where the record goes. It
//! stores nothing: whoever calls it saves that in its own transaction, or not.

use std::collections::BTreeMap;

use crm_kernel::{Error, Result};
use serde_json::json;
use urban_workflow::constants::{CANCEL_REMINDER_ACTION, EXPIRED_EVENT};
use urban_workflow::dsl::surface::{
    Event, Function, Handler, Initializer, Parameter, State, StateAction, Surface, Transition,
};
use urban_workflow::{
    BoxError, Engine, Output, RuleRegistry, RunContext, Transaction, Workflow, WorkflowLoader,
    WorkflowStore, WorkflowsConfig,
};

use crate::model::{self, Button, Definition, Moment};

/// What happens to a record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger<'a> {
    /// E.g. `account.updated`.
    Event(&'a str),
    /// Rank of its transition among those of the step, or of any of its cases.
    Button(usize),
    /// Nobody did anything: its records are ready.
    Records,
    /// Nor here: it stayed too long at its step.
    Expired,
}

/// Name of the script. The records follow versions, not names.
pub const NAME: &str = "Followed";
pub const START: &str = "start";
/// The rule of every condition: the guards are looked at in the database first.
const MET: &str = "Met";
const RULE: &str = "transition";

/// The engine only takes simple words, and none of its own.
fn state(step: &str) -> String {
    format!("s_{step}")
}

fn event(definition: &Definition, name: &str) -> Option<String> {
    let mut events = definition.events();
    let place = events.position(|(_, event)| event == name)?;
    Some(format!("e_{place}"))
}

fn button(step: &str, transition: usize) -> String {
    format!("b_{transition}_{step}")
}

fn records(step: &str) -> String {
    format!("r_{step}")
}

/// Where a record goes, and what is done on the way.
#[derive(Debug, PartialEq, Eq)]
pub struct Move {
    /// Key of the step.
    pub to: String,
    /// In this order: those of the step that it leaves, then those of the one that it
    /// enters. The rank of each one there.
    pub actions: Vec<(Moment, usize)>,
}

/// An action, whichever step has it: only one step is left, and one entered.
fn action((moment, rank): (Moment, usize)) -> String {
    match moment {
        Moment::Enter => format!("enter_{rank}"),
        // The engine knows nothing of them: no passage does them.
        Moment::During => format!("during_{rank}"),
        Moment::Exit => format!("exit_{rank}"),
    }
}

/// The workflow as the engine reads it.
fn script(definition: &Definition) -> String {
    let mut surface = Surface {
        name: NAME.to_owned(),
        version: 1,
        concurrency: 1,
        rules: vec![Function {
            name: MET.to_owned(),
            params: vec![Parameter {
                kind: "TEXT".to_owned(),
                name: RULE.to_owned(),
            }],
            ..Function::default()
        }],
        ..Surface::default()
    };
    let mut events = vec![START.to_owned()];
    if let Some(first) = definition.steps.first() {
        surface.initializers.push(Initializer {
            event: START.to_owned(),
            switch: state(&first.key),
            ..Initializer::default()
        });
    }
    for step in &definition.steps {
        let mut handlers: Vec<Handler> = Vec::new();
        for (rank, one) in step.transitions.iter().enumerate() {
            let name = match &one.event {
                Some(name) => event(definition, name).unwrap_or_default(),
                None if one.is_automatic() => records(&step.key),
                None => button(&step.key, step.lead(rank)),
            };
            let transition = Transition {
                when: match one.guard.is_some() || one.change.is_some() || one.records.is_some() {
                    true => format!("{MET}({RULE} = '{rank}')"),
                    false => String::new(),
                },
                switch: state(&one.to),
                ..Transition::default()
            };
            match handlers.iter_mut().find(|handler| handler.event == name) {
                Some(handler) => handler.transitions.push(transition),
                None => handlers.push(Handler {
                    event: name.clone(),
                    transitions: vec![transition],
                    ..Handler::default()
                }),
            }
            if !events.contains(&name) {
                events.push(name);
            }
        }
        // The engine asks for a reminder on entering, and takes it back on leaving: the
        // agenda of the CRM has its own, that also knows days of the calendar. See
        // [`crate::timing`].
        if let Some(one) = &step.expiration {
            handlers.push(Handler {
                expire_after: "1 MINUTE".to_owned(),
                transitions: vec![Transition {
                    switch: state(&one.to),
                    ..Transition::default()
                }],
                ..Handler::default()
            });
        }
        let mut actions = Vec::new();
        for (moment, trigger) in [(Moment::Enter, "ENTER"), (Moment::Exit, "EXIT")] {
            let all = (0..step.list(moment).len()).map(|rank| action((moment, rank)));
            let all: Vec<_> = all.collect();
            for name in &all {
                if !surface.actions.iter().any(|known| known.name == *name) {
                    surface.actions.push(Function {
                        name: name.clone(),
                        ..Function::default()
                    });
                }
            }
            if !all.is_empty() {
                let calls: Vec<_> = all.iter().map(|name| format!("{name}()")).collect();
                actions.push(StateAction {
                    trigger: trigger.to_owned(),
                    execute: format!("EXECUTE {}", calls.join(" ")),
                });
            }
        }
        surface.states.push(State {
            name: state(&step.key),
            handlers,
            actions,
            ..State::default()
        });
    }
    surface.events = events
        .into_iter()
        .map(|name| Event {
            name,
            ..Event::default()
        })
        .collect();
    surface.render()
}

/// The only record that the engine knows, and nothing written.
struct One(Option<Workflow>);

impl WorkflowStore for One {
    fn load(&self, _: &str) -> std::result::Result<Vec<Workflow>, BoxError> {
        Ok(self.0.iter().cloned().collect())
    }
}

impl Output for One {
    fn begin(&self) -> std::result::Result<Box<dyn Transaction + '_>, BoxError> {
        Ok(Box::new(Nothing))
    }
}

struct Nothing;

impl Transaction for Nothing {
    fn write(&mut self, _: &RunContext) -> std::result::Result<(), BoxError> {
        Ok(())
    }

    fn commit(self: Box<Self>) -> std::result::Result<(), BoxError> {
        Ok(())
    }
}

pub fn failed(error: urban_workflow::Error) -> Error {
    Error::Internal(format!("workflow engine: {error}"))
}

/// Has the engine read a script, and tell it that something happens to what is at this
/// state, or to something new. `told`: what the rules look at, by its name. `None` if
/// nothing came of it.
pub fn evaluate(
    script: &str,
    rules: RuleRegistry,
    at: Option<String>,
    name: &str,
    told: (&str, serde_json::Value),
) -> Result<Option<RunContext>> {
    let config = WorkflowLoader::new()
        .rules(rules)
        .load(script)
        .map_err(failed)?;
    let known = at.as_deref().map(|state| {
        let mut known = Workflow::new(NAME, 1, NAME);
        known.events.push(entered(state));
        known
    });
    let config = WorkflowsConfig::new().with(config).map_err(failed)?;
    // What expires only does at the state where it was asked for.
    let told = json!({ "Name": name, "ExternalId": NAME, "CurrentState": at, told.0: told.1 });
    let contexts = Engine::new(config, One(known)).evaluate(told);
    Ok(contexts.map_err(failed)?.pop())
}

/// `None` if it stays where it is. It can also leave its step for the same one.
fn run(
    definition: &Definition,
    at: Option<&str>,
    name: &str,
    met: &[usize],
) -> Result<Option<Move>> {
    let rules = RuleRegistry::new()
        .with(MET, [RULE], |context, asked| {
            let met = context.incoming_event.extended_datas.get(MET);
            let mut met = met.and_then(|met| met.as_array()).into_iter().flatten();
            met.any(|rank| rank.as_str().is_some() && rank.as_str() == asked.str(RULE))
        })
        .map_err(failed)?;
    let met: Vec<_> = met.iter().map(usize::to_string).collect();
    let told = (MET, json!(met));
    let context = evaluate(&script(definition), rules, at.map(state), name, told)?;
    let context = context.as_ref();
    let now = context.and_then(|context| context.workflow.current_state().strip_prefix("s_"));
    // The engine notes each step that it enters.
    let entered = context.and_then(|context| context.workflow.states.last());
    let done = context.into_iter().flat_map(|context| &context.actions);
    let done = done.filter(|done| ![EXPIRED_EVENT, CANCEL_REMINDER_ACTION].contains(&&*done.name));
    let done = done.map(|done| {
        let known = done.name.split_once('_').and_then(|(moment, rank)| {
            let moment = match moment {
                "enter" => Moment::Enter,
                "exit" => Moment::Exit,
                _ => return None,
            };
            Some((moment, rank.parse().ok()?))
        });
        known.ok_or_else(|| Error::Internal(format!("workflow engine: action {}", done.name)))
    });
    let actions = done.collect::<Result<_>>()?;
    Ok(entered.zip(now).map(|(_, now)| Move {
        to: now.to_owned(),
        actions,
    }))
}

/// How it came to the step where it is: the engine asks nothing more of the past.
fn entered(state: &str) -> urban_workflow::Event {
    urban_workflow::Event {
        name: START.to_owned(),
        uuid: uuid::Uuid::now_v7(),
        creation_date: None,
        event_date: None,
        integration_date: None,
        from_state: String::new(),
        to_state: state.to_owned(),
        dedup_hash: String::new(),
        actions: Vec::new(),
        extended_datas: serde_json::Map::new(),
    }
}

/// The step where a record starts.
pub fn start(definition: &Definition) -> Result<Move> {
    let first = run(definition, None, START, &[])?;
    first.ok_or_else(|| Error::Internal("workflow engine: no first step".to_owned()))
}

/// The step where a record at `step` goes, if it goes anywhere. `met`: the ranks of
/// the transitions of this step whose conditions are met.
pub fn advance(
    definition: &Definition,
    step: &str,
    trigger: Trigger<'_>,
    met: &[usize],
) -> Result<Option<Move>> {
    let name = match trigger {
        Trigger::Event(name) => event(definition, name),
        Trigger::Button(rank) => {
            let lead = definition.step(step).map(|step| step.lead(rank));
            lead.map(|lead| button(step, lead))
        }
        Trigger::Records => Some(records(step)),
        Trigger::Expired => Some(EXPIRED_EVENT.to_owned()),
    };
    let Some(name) = name else {
        return Ok(None);
    };
    run(definition, Some(step), &name, met)
}

/// The same by one of the transitions of this step, by its rank, whatever it expects.
pub fn force(definition: &Definition, step: &str, rank: usize) -> Result<Option<Move>> {
    let mut definition = definition.clone();
    let mut steps = definition.steps.iter_mut();
    let ways = steps
        .find(|one| one.key == step)
        .map(|step| &mut step.transitions);
    let Some((ways, to)) = ways.and_then(|ways| {
        let to = ways.get(rank)?.to.clone();
        Some((ways, to))
    }) else {
        return Ok(None);
    };
    // Alone, and by a button: none of the others is taken instead.
    *ways = vec![model::Transition {
        event: None,
        button: Some(Button::default()),
        guard: None,
        change: None,
        records: None,
        follows: BTreeMap::new(),
        matches: None,
        otherwise: None,
        to,
    }];
    advance(&definition, step, Trigger::Button(0), &[])
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn definition() -> Definition {
        serde_json::from_value(json!({
            "starts": [{ "event": "account.created" }],
            "steps": [
                // Words of the engine, and a key that starts with a letter only.
                { "key": "state", "labels": {}, "transitions": [
                    { "button": { "labels": {} }, "to": "on" },
                    { "button": { "labels": {} }, "guard": "g", "to": "end_2" },
                ] },
                { "key": "on", "labels": {}, "transitions": [
                    { "event": "account.updated", "guard": "a", "to": "end_2" },
                    { "event": "account.updated", "guard": "b", "to": "state" },
                    { "event": "m_x:deal.created", "to": "end_2" },
                    { "event": "m_x:deal.updated", "change": { "field": "f" }, "to": "end_2" },
                ] },
                { "key": "end_2", "labels": {}, "transitions": [] },
            ],
        }))
        .unwrap()
    }

    fn go(step: &str, trigger: Trigger<'_>, met: &[usize]) -> Option<String> {
        let moved = advance(&definition(), step, trigger, met).unwrap();
        moved.map(|moved| moved.to)
    }

    #[test]
    fn it_starts_at_the_first_step() {
        assert_eq!(start(&definition()).unwrap().to, "state");
    }

    #[test]
    fn a_button_only_works_at_its_step_and_once_its_guard_is_met() {
        assert_eq!(go("state", Trigger::Button(0), &[]).as_deref(), Some("on"));
        assert_eq!(go("on", Trigger::Button(0), &[]), None);
        assert_eq!(go("state", Trigger::Button(1), &[]), None);
        assert_eq!(
            go("state", Trigger::Button(1), &[1]).as_deref(),
            Some("end_2")
        );
    }

    #[test]
    fn a_button_takes_the_first_of_its_cases_that_is_met() {
        let mut definition = serde_json::to_value(definition()).unwrap();
        let close = json!({ "key": "close", "labels": {} });
        definition["steps"][0]["transitions"] = json!([
            { "button": close, "guard": "a", "to": "end_2" },
            { "button": { "labels": {} }, "to": "end_2" },
            { "button": close, "guard": "b", "to": "on" },
            { "button": close, "to": "other" },
        ]);
        let other = json!({ "key": "other", "labels": {}, "transitions": [] });
        definition["steps"].as_array_mut().unwrap().push(other);
        let definition: Definition = serde_json::from_value(definition).unwrap();
        let go = |rank, met: &[usize]| {
            let moved = advance(&definition, "state", Trigger::Button(rank), met).unwrap();
            moved.map(|moved| moved.to)
        };
        assert_eq!(go(0, &[0, 2, 3]).as_deref(), Some("end_2"));
        assert_eq!(go(0, &[2, 3]).as_deref(), Some("on"));
        assert_eq!(go(0, &[3]).as_deref(), Some("other"));
        // Any of its cases stands for it, and another button is none of them.
        assert_eq!(go(3, &[2, 3]).as_deref(), Some("on"));
        assert_eq!(go(1, &[1]).as_deref(), Some("end_2"));
        let forced = force(&definition, "state", 2).unwrap().unwrap();
        assert_eq!(forced.to, "on");
    }

    #[test]
    fn an_event_takes_the_first_way_whose_guard_is_met() {
        let updated = Trigger::Event("account.updated");
        assert_eq!(go("on", updated, &[]), None);
        assert_eq!(go("on", updated, &[1]).as_deref(), Some("state"));
        assert_eq!(go("on", updated, &[0, 1]).as_deref(), Some("end_2"));
        let changed = Trigger::Event("m_x:deal.updated");
        assert_eq!(go("on", changed, &[]), None);
        assert_eq!(go("on", changed, &[3]).as_deref(), Some("end_2"));
        let made = Trigger::Event("m_x:deal.created");
        assert_eq!(go("on", made, &[]).as_deref(), Some("end_2"));
    }

    #[test]
    fn it_goes_on_by_itself_once_the_records_are_ready() {
        let mut definition = serde_json::to_value(definition()).unwrap();
        let ways = definition["steps"][1]["transitions"].as_array_mut();
        let ways = ways.unwrap();
        let first = ways.len();
        for to in ["state", "end_2"] {
            ways.push(json!({ "to": to, "records": { "object": "contact" } }));
        }
        let definition: Definition = serde_json::from_value(definition).unwrap();
        let go = |step, trigger, met: &[usize]| {
            let moved = advance(&definition, step, trigger, met).unwrap();
            moved.map(|moved| moved.to)
        };
        let ready = Trigger::Records;
        assert_eq!(go("on", ready, &[]), None);
        assert_eq!(go("on", ready, &[first]).as_deref(), Some("state"));
        assert_eq!(go("on", ready, &[first + 1]).as_deref(), Some("end_2"));
        assert_eq!(go("state", ready, &[0]), None);
        // An event does not have it go on.
        let updated = Trigger::Event("account.updated");
        assert_eq!(go("on", updated, &[first]), None);
    }

    #[test]
    fn a_step_that_expires_leads_elsewhere_with_its_actions() {
        let mut definition = serde_json::to_value(definition()).unwrap();
        let action = |key| json!([{ "key": key, "service": "crm:fill_field" }]);
        definition["steps"][1]["exit_actions"] = action("a");
        definition["steps"][1]["expiration"] =
            json!({ "after": { "amount": 15, "unit": "day" }, "to": "end_2" });
        definition["steps"][2]["actions"] = action("b");
        let definition: Definition = serde_json::from_value(definition).unwrap();
        let moved = advance(&definition, "on", Trigger::Expired, &[]);
        let moved = moved.unwrap().unwrap();
        assert_eq!(moved.to, "end_2");
        assert_eq!(moved.actions, [(Moment::Exit, 0), (Moment::Enter, 0)]);
        // What the engine notes for itself on entering and on leaving is no action.
        let entered = advance(&definition, "state", Trigger::Button(0), &[]);
        assert_eq!(entered.unwrap().unwrap().actions, []);
        let left = advance(&definition, "on", Trigger::Event("m_x:deal.created"), &[]);
        let done = [(Moment::Exit, 0), (Moment::Enter, 0)];
        assert_eq!(left.unwrap().unwrap().actions, done);
        assert_eq!(force(&definition, "on", 0).unwrap().unwrap().to, "end_2");
        let never = advance(&definition, "state", Trigger::Expired, &[]);
        assert_eq!(never.unwrap(), None);
    }

    #[test]
    fn a_record_can_leave_a_step_for_the_same_one() {
        let mut definition = serde_json::to_value(definition()).unwrap();
        let action = |key| json!([{ "key": key, "service": "crm:fill_field" }]);
        definition["steps"][1]["actions"] = action("a");
        definition["steps"][1]["exit_actions"] = action("b");
        for rank in [0, 2] {
            definition["steps"][1]["transitions"][rank]["to"] = json!("on");
        }
        let definition: Definition = serde_json::from_value(definition).unwrap();
        let again = Some(Move {
            to: "on".to_owned(),
            actions: vec![(Moment::Exit, 0), (Moment::Enter, 0)],
        });
        let made = Trigger::Event("m_x:deal.created");
        assert_eq!(advance(&definition, "on", made, &[]).unwrap(), again);
        let updated = Trigger::Event("account.updated");
        assert_eq!(advance(&definition, "on", updated, &[0]).unwrap(), again);
        assert_eq!(force(&definition, "on", 0).unwrap(), again);
        // Nothing is met: it stays, and nothing is done.
        assert_eq!(advance(&definition, "on", updated, &[]).unwrap(), None);
    }

    #[test]
    fn an_event_without_effect_changes_nothing() {
        for name in ["account.created", "account.updated", "account.archived"] {
            assert_eq!(go("state", Trigger::Event(name), &[0, 1]), None, "{name}");
            assert_eq!(go("end_2", Trigger::Event(name), &[]), None, "{name}");
        }
    }

    #[test]
    fn a_way_that_is_forced_is_taken_instead_of_the_others() {
        let mut definition = serde_json::to_value(definition()).unwrap();
        let action = |key| json!([{ "key": key, "service": "crm:fill_field" }]);
        definition["steps"][1]["exit_actions"] = action("a");
        definition["steps"][0]["actions"] = action("b");
        let ways = definition["steps"][1]["transitions"].as_array_mut();
        ways.unwrap()
            .push(json!({ "to": "state", "records": { "object": "contact" } }));
        let definition: Definition = serde_json::from_value(definition).unwrap();
        // Two of them wait for the same event, the last one for records.
        for (rank, to) in [(0, "end_2"), (1, "state"), (3, "end_2"), (4, "state")] {
            let moved = force(&definition, "on", rank).unwrap().unwrap();
            assert_eq!(moved.to, to, "{rank}");
            let enters = (to == "state").then_some((Moment::Enter, 0));
            let done: Vec<_> = [(Moment::Exit, 0)].into_iter().chain(enters).collect();
            assert_eq!(moved.actions, done, "{rank}");
        }
        assert_eq!(force(&definition, "on", 5).unwrap(), None);
        assert_eq!(force(&definition, "end_2", 0).unwrap(), None);
    }

    #[test]
    fn what_is_done_on_leaving_comes_before_what_is_done_on_entering() {
        let mut definition = serde_json::to_value(definition()).unwrap();
        let actions = |count: usize| -> Vec<_> {
            let one = |rank| json!({ "key": format!("a{rank}"), "service": "crm:fill_field" });
            (0..count).map(one).collect()
        };
        definition["steps"][0]["actions"] = json!(actions(1));
        definition["steps"][0]["exit_actions"] = json!(actions(2));
        definition["steps"][1]["actions"] = json!(actions(12));
        let definition: Definition = serde_json::from_value(definition).unwrap();
        assert_eq!(start(&definition).unwrap().actions, [(Moment::Enter, 0)]);
        let moved = advance(&definition, "state", Trigger::Button(0), &[]);
        let expected = (0..2).map(|rank| (Moment::Exit, rank));
        let expected = expected.chain((0..12).map(|rank| (Moment::Enter, rank)));
        assert_eq!(
            moved.unwrap().unwrap().actions,
            expected.collect::<Vec<_>>()
        );
        let moved = advance(&definition, "on", Trigger::Event("m_x:deal.created"), &[]);
        assert_eq!(moved.unwrap().unwrap().actions, []);
    }
}
