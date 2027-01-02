//! What a program says of an automation, line by line, over what it already has: the same as
//! for a workflow, see [`crate::drafting`]. A box is a step that does a single thing, and its
//! arrows are added here.

use std::collections::{BTreeMap, HashMap};

use crm_kernel::building::Wrong;
use crm_kernel::{Error, Reason as Common, Result, TenantTx};
use serde_json::{Value, json};

use super::model::{Automation, Box, Limit, Next, Outcome, Way, path_of};
use crate::Reason;
use crate::drafting::{
    self as lines, ACTIONS, About, Draft as Steps, Given, KEY, STARTS, STEPS, VALUES, lines_of,
    text,
};
use crate::model::Moment;

pub const BOXES: &str = "boxes";
pub const ARROWS: &str = "arrows";
pub const BOX: &str = "box";
pub const WHEN: &str = "when";
pub const TO: &str = "to";
pub const MAX: &str = "max";
pub const THEN: &str = "then";

/// Where an arrow leads when nothing comes after its last time.
pub const END: &str = "end";

/// What a box is told of: its service, and what this one has to know first.
pub const OF_BOX: [&str; 6] = [
    "service",
    "object",
    "field",
    "event",
    "automation",
    "find_first",
];

pub fn outcome(name: &str) -> Option<Outcome> {
    Outcome::ALL.into_iter().find(|one| one.name() == name)
}

pub fn arrow_key(of: &str, outcome: Outcome) -> String {
    format!("{of}/{}", outcome.name())
}

// ---- What there is, as lines

pub fn box_line(one: &Box) -> Given {
    let mut line = lines::action_line(&one.key, Moment::Enter, &one.action());
    line.retain(|name, _| name == KEY || OF_BOX.contains(&name.as_str()));
    line
}

pub fn arrow_line(of: &str, outcome: Outcome, way: &Way) -> Given {
    let mut line = Given::from_iter([
        (KEY.to_owned(), json!(arrow_key(of, outcome))),
        (BOX.to_owned(), json!(of)),
        (WHEN.to_owned(), json!(outcome.name())),
        (TO.to_owned(), json!(way.to)),
    ]);
    if let Some(limit) = &way.limit {
        if let Some(max) = limit.max {
            line.insert(MAX.to_owned(), json!(max));
        }
        let then = limit.exit.as_ref().map(|next| match next {
            Next::End => END,
            Next::Box(key) => key,
        });
        if let Some(then) = then {
            line.insert(THEN.to_owned(), json!(then));
        }
    }
    line
}

/// Where its values come from, each with the box that has it.
pub fn value_lines(one: &Box) -> Vec<Given> {
    let all = lines::value_lines(&one.action()).into_iter();
    all.map(|line| renamed(line, "action", BOX)).collect()
}

fn renamed(mut line: Given, from: &str, to: &str) -> Given {
    if let Some(value) = line.remove(from) {
        line.insert(to.to_owned(), value);
    }
    line
}

fn listed(all: impl IntoIterator<Item = Given>) -> Value {
    Value::Array(all.into_iter().map(Value::Object).collect())
}

/// Every line, by table.
pub fn told_as_lines(automation: &Automation) -> Given {
    let starts = automation.starts.iter().enumerate();
    let arrows = automation.boxes.iter().flat_map(|one| {
        let ways = Outcome::ALL.into_iter();
        ways.filter_map(|outcome| Some(arrow_line(&one.key, outcome, one.way(outcome)?)))
    });
    Given::from_iter([
        (
            STARTS.to_owned(),
            listed(starts.map(|(rank, one)| lines::start_line(rank, one))),
        ),
        (
            BOXES.to_owned(),
            listed(automation.boxes.iter().map(box_line)),
        ),
        (ARROWS.to_owned(), listed(arrows)),
        (
            VALUES.to_owned(),
            listed(automation.boxes.iter().flat_map(value_lines)),
        ),
    ])
}

// ---- What is said, over what there is

/// An automation being changed.
pub struct Draft {
    /// Its boxes, without their arrows.
    steps: Steps,
    ways: BTreeMap<(String, Outcome), Way>,
    /// The line of each box that was said, in the order of those of `steps`.
    boxes: Vec<usize>,
    arrows: HashMap<(String, Outcome), usize>,
    wrong: Vec<Wrong>,
}

impl Draft {
    pub fn of(automation: &Automation) -> Self {
        let mut definition = automation.as_steps();
        for step in &mut definition.steps {
            step.transitions.clear();
        }
        let ways = automation.boxes.iter().flat_map(|one| {
            let ways = Outcome::ALL.into_iter();
            ways.filter_map(|outcome| Some(((one.key.clone(), outcome), one.way(outcome)?.clone())))
        });
        Self {
            ways: ways.collect(),
            steps: Steps::of(&definition),
            boxes: Vec::new(),
            arrows: HashMap::new(),
            wrong: Vec::new(),
        }
    }

    /// As it would be saved.
    pub fn automation(&self) -> Automation {
        let definition = &self.steps.definition;
        let boxes = definition.steps.iter().filter_map(|step| {
            let action = step.actions.first()?;
            let way = |outcome| self.ways.get(&(step.key.clone(), outcome)).cloned();
            Some(Box {
                key: step.key.clone(),
                service: action.service.clone(),
                context: action.context.clone(),
                find_first: action.find_first,
                values: action.values.clone(),
                started: way(Outcome::Started),
                succeeded: way(Outcome::Succeeded),
                failed: way(Outcome::Failed),
            })
        });
        Automation {
            starts: definition.starts.clone(),
            boxes: boxes.collect(),
        }
    }

    fn refuse(&mut self, (table, at): (&str, usize), column: &str, error: Error) {
        self.wrong.push(Wrong {
            field: format!("{table}[{at}].{column}"),
            error,
        });
    }

    /// Everything that is said, but the values of the boxes: see [`Self::fill`].
    pub fn say(&mut self, given: &Given, about: &About<'_>) {
        let said = lines_of(given, BOXES);
        let there = self.steps.definition.steps.iter();
        let mut taken: Vec<String> = there.map(|one| one.key.clone()).collect();
        taken.extend(
            said.iter()
                .filter_map(|line| text(line, KEY))
                .map(str::to_owned),
        );
        let (mut keys, mut steps, mut actions) = (Vec::new(), Vec::new(), Vec::new());
        for (at, mut line) in said.into_iter().enumerate() {
            let key = text(&line, KEY).map(str::to_owned);
            let key = key.unwrap_or_else(|| next_key(&mut taken));
            if keys.contains(&key) {
                let error = Error::conflict(Reason::BoxKeyTaken { key });
                self.refuse((BOXES, at), KEY, error);
                continue;
            }
            line.retain(|name, _| OF_BOX.contains(&name.as_str()));
            line.insert(KEY.to_owned(), json!(key));
            line.insert("step".to_owned(), json!(key));
            steps.push(Given::from_iter([(KEY.to_owned(), json!(key))]));
            actions.push(line);
            self.boxes.push(at);
            keys.push(key);
        }
        let mut whole = Given::from_iter([
            (STEPS.to_owned(), listed(steps)),
            (ACTIONS.to_owned(), listed(actions)),
        ]);
        if let Some(starts) = given.get(STARTS) {
            whole.insert(STARTS.to_owned(), starts.clone());
        }
        self.steps.say(&whole, about);
        for (at, line) in lines_of(given, ARROWS).iter().enumerate() {
            self.say_arrow(at, line);
        }
    }

    fn say_arrow(&mut self, at: usize, line: &Given) {
        let required = || Error::invalid(Common::Required);
        let Some(of) = text(line, BOX) else {
            return self.refuse((ARROWS, at), BOX, required());
        };
        if self.steps.definition.step(of).is_none() {
            let error = Error::invalid(Reason::NoSuchBox);
            return self.refuse((ARROWS, at), BOX, error);
        }
        let Some(outcome) = text(line, WHEN).and_then(outcome) else {
            return self.refuse((ARROWS, at), WHEN, required());
        };
        let spot = (of.to_owned(), outcome);
        if self.arrows.contains_key(&spot) {
            let error = Error::conflict(Reason::ArrowTwice);
            return self.refuse((ARROWS, at), WHEN, error);
        }
        let mut way = self.ways.get(&spot).cloned().unwrap_or(Way {
            to: String::new(),
            limit: None,
        });
        if line.contains_key(TO) {
            way.to = text(line, TO).unwrap_or_default().to_owned();
        }
        if way.to.is_empty() {
            self.refuse((ARROWS, at), TO, required());
        }
        let mut limit = way.limit.take().unwrap_or(Limit {
            max: None,
            exit: None,
        });
        if let Some(max) = line.get(MAX) {
            // What is no such number is refused as one that is out of range.
            limit.max = max.as_f64().map(|max| match max.fract() == 0.0 {
                true => format!("{max:.0}").parse().unwrap_or(0),
                false => 0,
            });
        }
        if line.contains_key(THEN) {
            limit.exit = text(line, THEN).map(|then| match then {
                END => Next::End,
                key => Next::Box(key.to_owned()),
            });
        }
        way.limit = (limit.max.is_some() || limit.exit.is_some()).then_some(limit);
        self.ways.insert(spot.clone(), way);
        self.arrows.insert(spot, at);
    }

    /// Where the values of the boxes come from, once the fields of their services are known.
    pub async fn fill(
        &mut self,
        tx: &mut TenantTx,
        given: &Given,
        about: &About<'_>,
    ) -> Result<()> {
        let values = lines_of(given, VALUES).into_iter();
        let values = values.map(|line| renamed(line, BOX, "action"));
        let given = Given::from_iter([(VALUES.to_owned(), listed(values))]);
        self.steps.fill(tx, &given, about).await
    }

    /// Has it start with this box.
    pub fn start_with(&mut self, place: usize) {
        self.steps.definition.steps[..=place].rotate_right(1);
    }

    /// The boxes that were talked about.
    pub fn said_boxes(&self) -> impl Iterator<Item = &str> {
        self.steps.said_actions()
    }

    /// The table and the key of the only thing that was said.
    pub fn only_one(&self) -> Option<(&'static str, String)> {
        match self.steps.only_one() {
            Some((STEPS | ACTIONS, key)) => Some((BOXES, key)),
            Some(start) => Some(start),
            None => {
                let (of, outcome) = self.arrows.keys().next()?;
                Some((ARROWS, arrow_key(of, *outcome)))
            }
        }
    }

    /// What is refused already, where it was said.
    pub fn wrong(&mut self) -> Vec<Wrong> {
        let mut all = std::mem::take(&mut self.wrong);
        let theirs = std::mem::take(&mut self.steps.wrong);
        all.extend(theirs.into_iter().map(|one| Wrong {
            field: self.ours(&one.field),
            ..one
        }));
        all
    }

    /// Where something that is refused was said. `path`: among the settings of the
    /// automation, or of its boxes as steps.
    pub fn told_at(&self, path: &str) -> String {
        let path = path_of(path);
        let inside = path.strip_prefix("definition.boxes[");
        let Some((place, rest)) = inside.and_then(|inside| inside.split_once(']')) else {
            return match path.as_str() {
                "definition.boxes" => BOXES.to_owned(),
                other => self.ours(&self.steps.told_at(other)),
            };
        };
        let rest = rest.trim_start_matches('.');
        let (name, column) = rest.split_once('.').unwrap_or((rest, ""));
        if let Some(outcome) = outcome(name) {
            let steps = &self.steps.definition.steps;
            let step = place.parse::<usize>().ok().and_then(|at| steps.get(at));
            let of = step.map(|one| one.key.clone()).unwrap_or_default();
            let column = match column {
                "limit.exit" => THEN,
                "limit" | "limit.max" => MAX,
                _ => TO,
            };
            let key = arrow_key(&of, outcome);
            return match self.arrows.get(&(of, outcome)) {
                Some(at) => format!("{ARROWS}[{at}].{column}"),
                None => format!("{ARROWS}.{key}.{column}"),
            };
        }
        let rest = match rest {
            "" => String::new(),
            rest => format!(".{rest}"),
        };
        let path = format!("definition.steps[{place}].actions[0]{rest}");
        self.ours(&self.steps.told_at(&path))
    }

    /// The same place, in the words of an automation.
    fn ours(&self, field: &str) -> String {
        for table in [ACTIONS, STEPS] {
            let Some(rest) = field.strip_prefix(table) else {
                continue;
            };
            let said = rest.strip_prefix('[').and_then(|rest| rest.split_once(']'));
            let at = said.and_then(|(at, rest)| {
                let at = self.boxes.get(at.parse::<usize>().ok()?)?;
                Some((at, rest))
            });
            return match at {
                Some((at, rest)) => format!("{BOXES}[{at}]{rest}"),
                None => format!("{BOXES}{rest}"),
            };
        }
        match field.strip_suffix("].action") {
            Some(rest) if rest.starts_with(VALUES) => format!("{rest}].{BOX}"),
            _ => field.to_owned(),
        }
    }
}

/// « box_3 », as the screen calls them.
fn next_key(taken: &mut Vec<String>) -> String {
    let mut ranks = 1..;
    let key = loop {
        let rank = ranks.next().unwrap_or(1);
        let key = format!("box_{rank}");
        if !taken.contains(&key) {
            break key;
        }
    };
    taken.push(key.clone());
    key
}

#[cfg(test)]
mod tests {
    use crm_guards::Catalogue;

    use super::super::model::tests::{read, welcome};
    use super::*;
    use crate::wrongs::Wrongs;

    fn given(value: Value) -> Given {
        value.as_object().cloned().unwrap()
    }

    fn said(before: &Automation, value: Value) -> Draft {
        let mut draft = Draft::of(before);
        let about = About {
            catalogue: &Catalogue::default(),
            object: "account",
        };
        draft.say(&given(value), &about);
        draft
    }

    fn fields(draft: &mut Draft) -> Vec<(String, String)> {
        let all = draft.wrong().into_iter().map(|one| {
            let reason = one.error.reason().unwrap()["reason"].clone();
            (one.field, reason.as_str().unwrap().to_owned())
        });
        all.collect()
    }

    fn empty() -> Automation {
        read(json!({ "boxes": [] }))
    }

    /// Sends a message, tries again after an hour three times at most, then makes a record.
    fn sending() -> Value {
        json!({
            "boxes": [
                { "service": "m_phone:send_sms" },
                { "key": "wait", "service": "crm:wait" },
                { "service": "crm:create_record", "object": "m_support.ticket" },
            ],
            "arrows": [
                { "box": "box_1", "when": "failed", "to": "wait", "max": 3, "then": "box_2" },
                { "box": "wait", "when": "succeeded", "to": "box_1" },
            ],
        })
    }

    #[test]
    fn it_is_said_at_once_and_told_the_same() {
        let mut draft = said(&empty(), sending());
        assert!(draft.wrong().is_empty());
        let made = draft.automation().validated().unwrap();
        let keys: Vec<_> = made.boxes.iter().map(|one| &*one.key).collect();
        assert_eq!(keys, ["box_1", "wait", "box_2"]);
        let told = told_as_lines(&made);
        assert_eq!(
            told[ARROWS][0],
            json!({ "key": "box_1/failed", "box": "box_1", "when": "failed",
                    "to": "wait", "max": 3, "then": "box_2" })
        );
        // Given back as it is, nothing changes.
        let again = said(&made, Value::Object(told)).automation();
        assert_eq!(again, made);
    }

    #[test]
    fn what_is_left_out_is_kept() {
        let before = read(welcome()).validated().unwrap();
        let change = json!({ "arrows": [{ "box": "message", "when": "failed", "max": 5 }] });
        let after = said(&before, change).automation();
        let mut expected = before.clone();
        let limit = expected.boxes[1].failed.as_mut().unwrap().limit.as_mut();
        limit.unwrap().max = Some(5);
        assert_eq!(after, expected);
    }

    #[test]
    fn everything_refused_is_told_where_it_was_said() {
        let mut draft = said(
            &empty(),
            json!({
                "boxes": [{ "key": "one" }, { "key": "one" }, { "key": "two", "service": "x" }],
                "arrows": [
                    { "box": "nobody", "when": "failed", "to": "one" },
                    { "box": "one", "when": "succeeded", "to": "two" },
                    { "box": "one", "when": "succeeded", "to": "one" },
                    { "box": "two", "when": "succeeded", "to": "one" },
                    { "box": "two", "when": "failed" },
                ],
            }),
        );
        let found = fields(&mut draft);
        let is = |field: &str, reason: &str| {
            let told = (field.to_owned(), reason.to_owned());
            assert!(found.contains(&told), "{field} in {found:?}");
        };
        is("boxes[1].key", "box_key_taken");
        is("arrows[0].box", "no_such_box");
        is("arrows[2].when", "arrow_twice");
        is("arrows[4].to", "required");
        let mut wrong = Wrongs::default();
        draft.automation().cleaned(&mut wrong);
        let all = wrong.all().into_iter();
        let all = all.map(|one| draft.told_at(&format!("definition.{}", one.field().unwrap())));
        let all: Vec<_> = all.collect();
        for field in ["boxes[0].service", "arrows[3].max"] {
            assert!(all.iter().any(|one| one == field), "{field} in {all:?}");
        }
    }

    #[test]
    fn it_starts_with_another_box() {
        let before = read(welcome());
        let mut draft = Draft::of(&before);
        draft.start_with(2);
        let keys = draft.automation().boxes.into_iter().map(|one| one.key);
        let keys: Vec<_> = keys.collect();
        assert_eq!(keys, ["tell", "ticket", "message", "mark"]);
    }
}
