//! What moves an automation from a box to another: the same engine as for the workflows,
//! see [`crate::engine`]. Each box is a state, whose service is called on entering it, and
//! each outcome an event. A way back is a transition with a rule, that is only met as long
//! as the way was not taken too many times; the next one is what comes after.
//!
//! What starts as soon as a service is called does not wait for its answer: the box is then
//! asked twice, for [`Outcome::Started`] and later for one of the other two, and each answer
//! is a branch of its own. They share what was taken: whatever the branches, a way back is
//! never taken more than its limit in a run.

use std::collections::BTreeMap;

use crm_kernel::{Error, Result};
use serde_json::json;
use urban_workflow::RuleRegistry;
use urban_workflow::dsl::surface::{
    Event, Function, Handler, Initializer, Parameter, State, StateAction, Surface, Transition,
};

use super::model::{Automation, Next, Outcome};
use crate::engine::{NAME, START, evaluate, failed};

/// The rule of a way back.
const BELOW: &str = "Below";
const WAY: &str = "way";
const MAX: &str = "most";
/// Calls the service of the box.
const CALL: &str = "call";
/// Where a branch ends. No box is named so: they have a prefix.
const END: &str = "finished";

/// How many times each way back was taken since the automation started: to keep with it.
pub type Taken = BTreeMap<String, u32>;

fn state(key: &str) -> String {
    format!("b_{key}")
}

fn target(next: Option<&str>) -> String {
    next.map_or_else(|| END.to_owned(), state)
}

/// Name of a way among those taken.
fn way(key: &str, outcome: Outcome) -> String {
    format!("{key}.{}", outcome.name())
}

/// The automation as the engine reads it.
fn script(automation: &Automation) -> String {
    let parameter = |name: &str| Parameter {
        kind: "TEXT".to_owned(),
        name: name.to_owned(),
    };
    let first = automation.boxes.first().map(|one| one.key.as_str());
    let states = automation.boxes.iter().map(|one| State {
        name: state(&one.key),
        actions: vec![StateAction {
            trigger: "ENTER".to_owned(),
            execute: format!("EXECUTE {CALL}()"),
        }],
        handlers: Outcome::ALL
            .into_iter()
            .map(|outcome| {
                let to = one.way(outcome);
                let mut transitions = Vec::new();
                let mut next = to.map(|way| way.to.as_str());
                if let Some((to, limit)) = to.and_then(|to| Some((to, to.limit.as_ref()?))) {
                    let max = limit.max.unwrap_or_default();
                    let way = way(&one.key, outcome);
                    transitions.push(Transition {
                        when: format!("{BELOW}({WAY} = '{way}', {MAX} = '{max}')"),
                        switch: state(&to.to),
                        ..Transition::default()
                    });
                    next = match &limit.exit {
                        Some(Next::Box(key)) => Some(key),
                        _ => None,
                    };
                }
                transitions.push(Transition {
                    switch: target(next),
                    ..Transition::default()
                });
                Handler {
                    event: outcome.name().to_owned(),
                    transitions,
                    ..Handler::default()
                }
            })
            .collect(),
        ..State::default()
    });
    let end = State {
        name: END.to_owned(),
        ..State::default()
    };
    let events = [START].into_iter().chain(Outcome::ALL.map(Outcome::name));
    let surface = Surface {
        name: NAME.to_owned(),
        version: 1,
        concurrency: 1,
        rules: vec![Function {
            name: BELOW.to_owned(),
            params: vec![parameter(WAY), parameter(MAX)],
            ..Function::default()
        }],
        actions: vec![Function {
            name: CALL.to_owned(),
            ..Function::default()
        }],
        initializers: vec![Initializer {
            event: START.to_owned(),
            switch: target(first),
            ..Initializer::default()
        }],
        states: states.chain([end]).collect(),
        events: events
            .map(|name| Event {
                name: name.to_owned(),
                ..Event::default()
            })
            .collect(),
        ..Surface::default()
    };
    surface.render()
}

/// The box whose service is called next. `None` once it ends.
fn run(
    automation: &Automation,
    at: Option<&str>,
    name: &str,
    taken: &Taken,
) -> Result<Option<String>> {
    let rules = RuleRegistry::new()
        .with(BELOW, [WAY, MAX], |context, asked| {
            let taken = context.incoming_event.extended_datas.get(BELOW);
            let taken = taken.and_then(|taken| taken.get(asked.str(WAY)?)?.as_u64());
            let max = asked.str(MAX).and_then(|max| max.parse().ok());
            taken.unwrap_or_default() < max.unwrap_or_default()
        })
        .map_err(failed)?;
    let told = (BELOW, json!(taken));
    let context = evaluate(&script(automation), rules, at.map(state), name, told)?;
    let lost = || Error::Internal(format!("workflow engine: nothing after {name}"));
    let context = context.ok_or_else(lost)?;
    let now = context.workflow.current_state();
    let next = now.strip_prefix("b_").map(str::to_owned);
    if next.is_none() && now != END || next.is_some() != (context.actions.len() == 1) {
        return Err(lost());
    }
    Ok(next)
}

/// The box where it starts. Fails for an automation that the engine cannot follow.
pub fn start(automation: &Automation) -> Result<Option<String>> {
    run(automation, None, START, &Taken::new())
}

/// The box that comes after this one, once its call went so. `None` if this branch ends.
/// `taken` then counts the way back, if it took one.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "nothing has an automation run yet, only start is asked"
    )
)]
pub fn advance(
    automation: &Automation,
    at: &str,
    outcome: Outcome,
    taken: &mut Taken,
) -> Result<Option<String>> {
    let next = run(automation, Some(at), outcome.name(), taken)?;
    let to = automation.find(at).and_then(|one| one.way(outcome));
    // What comes after the last time is never the same box: it would be without end.
    if let Some(to) = to.filter(|to| to.limit.is_some())
        && next.as_ref() == Some(&to.to)
    {
        *taken.entry(way(at, outcome)).or_default() += 1;
    }
    Ok(next)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::super::model::tests::{read, welcome};
    use super::*;

    fn sound(automation: Value) -> Automation {
        read(automation).validated().unwrap()
    }

    #[test]
    fn the_engine_follows_the_three_ways_out_of_a_box() {
        let one = |key: &str| json!({ "key": key, "service": "crm:fill_field" });
        let mut first = one("state");
        for (outcome, to) in [("started", "a"), ("succeeded", "end"), ("failed", "c")] {
            first[outcome] = json!({ "to": to });
        }
        let automation = json!({ "boxes": [first, one("a"), one("end"), one("c")] });
        let automation = sound(automation);
        assert_eq!(start(&automation).unwrap().as_deref(), Some("state"));
        let mut taken = Taken::new();
        for (outcome, to) in [
            (Outcome::Started, "a"),
            (Outcome::Succeeded, "end"),
            (Outcome::Failed, "c"),
        ] {
            let next = advance(&automation, "state", outcome, &mut taken).unwrap();
            assert_eq!(next.as_deref(), Some(to));
            // Nothing after it: this branch ends.
            assert_eq!(advance(&automation, to, outcome, &mut taken).unwrap(), None);
        }
        assert!(taken.is_empty());
    }

    #[test]
    fn a_way_back_is_taken_so_many_times_then_comes_the_exit() {
        let automation = sound(welcome());
        let mut taken = Taken::new();
        let mut fail = || advance(&automation, "message", Outcome::Failed, &mut taken).unwrap();
        for _ in 0..3 {
            assert_eq!(fail().as_deref(), Some("message"));
        }
        assert_eq!(fail().as_deref(), Some("mark"));
        assert_eq!(taken, Taken::from([("message.failed".to_owned(), 3)]));
        // Another run has its own.
        let next = advance(&automation, "message", Outcome::Failed, &mut Taken::new());
        assert_eq!(next.unwrap().as_deref(), Some("message"));
    }

    #[test]
    fn whatever_happens_it_ends() {
        let mut automation = welcome();
        // A round of three boxes inside another one.
        automation["boxes"][3]["succeeded"] =
            json!({ "to": "ticket", "limit": { "max": 2, "exit": "end" } });
        automation["boxes"][2]["started"] = json!({ "to": "mark" });
        let automation = sound(automation);
        // Each choice is always the same one: the worst that can happen.
        for choices in 0..3_usize.pow(4) {
            let mut taken = Taken::new();
            let mut at = start(&automation).unwrap();
            let mut calls = 0;
            while let Some(key) = at {
                calls += 1;
                assert!(calls < 100, "without end: {choices}");
                let place = automation.boxes.iter().position(|one| one.key == key);
                let digit = 3_usize.pow(u32::try_from(place.unwrap()).unwrap());
                let outcome = Outcome::ALL[choices / digit % 3];
                at = advance(&automation, &key, outcome, &mut taken).unwrap();
            }
        }
    }
}
