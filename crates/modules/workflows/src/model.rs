//! What a tenant sets of a workflow. Nothing here reads the database.

use std::collections::{BTreeMap, BTreeSet};

pub use crm_filling::copied;
use crm_kernel::culture::{Labels, Language};
use crm_kernel::{Error, IN_CHARGE, Reason as Common, Result};
use crm_presets::{Composed, Fill, Fills, Sharing, Since};
use crm_schemas::{MAX_OBJECT_KEY as MAX_LENGTH, is_key};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;
use uuid::Uuid;

use crate::Reason;
use crate::asking::{self, Asked};
use crate::composing::{self, Origin};
use crate::delay::{Delay, Unit};
use crate::wrongs::Wrongs;

/// Most days that a date can be counted from a step.
const MAX_DAYS: u16 = 3650;

/// Steps, and what leads from one to another. The first step is where it starts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WorkflowDefinition")]
pub struct Definition {
    /// A record can follow it several times at once. Not unless someone asks for it.
    #[serde(default)]
    pub multiple: bool,
    pub starts: Vec<Start>,
    pub steps: Vec<Step>,
    /// Whether each step still knows the event that started it: those of an automation do,
    /// see [`crate::automations`]. Never kept.
    #[serde(skip)]
    #[ts(skip)]
    pub remembers: bool,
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
    /// For an event that the tenant made, by type of the record that it is sent from: the
    /// place of the one that follows the workflow, `record` or `record.<relation>`. A
    /// record of the type that the workflow follows is followed itself, unless it is there.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(optional, as = "Option<BTreeMap<String, String>>")]
    pub follows: BTreeMap<String, String>,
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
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
    pub actions: Vec<Action>,
    /// The same on leaving it. Not kept when there is none: the versions made before it
    /// existed stay the same.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<Action>>")]
    pub exit_actions: Vec<Action>,
    /// What is done while it is there, each one some time after it entered. Done in the
    /// order of time, then in this one. Not kept when there is none, for the same reason.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<Action>>")]
    pub timed_actions: Vec<Action>,
    /// What leads out of it. Without any, nor an expiration, it is an end.
    pub transitions: Vec<Transition>,
    /// Where a record goes by itself when it stays there too long. Not kept when there is
    /// none, for the same reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub expiration: Option<Expiration>,
    /// How long it is normal to stay there. Longer, the record is told as late, and nothing
    /// else happens to it. Not kept when there is none, for the same reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub normal: Option<Delay>,
}

/// The only one of a step. It counts from when the record entered it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WorkflowExpiration")]
pub struct Expiration {
    pub after: Delay,
    /// Key of the step that it leads to.
    pub to: String,
}

/// The call of a service, with where each of its fields comes from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WorkflowAction")]
pub struct Action {
    /// Among those of the workflow: the next ones name the record that it makes so.
    pub key: String,
    /// Full name of the service: `crm:create_record`.
    pub service: String,
    /// What the service has to know first: the type of record, for instance.
    #[serde(default)]
    pub context: BTreeMap<String, String>,
    /// Key of the guard that the record must meet. If it does not, the action is
    /// skipped.
    #[serde(default)]
    pub guard: Option<String>,
    /// How long after the record entered the step. Only for what is done during it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub after: Option<Delay>,
    /// Only for one that adds a record: uses the one that is the same for a duplicate rule, if
    /// there is one. See [`crate::finding`].
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub find_first: bool,
    /// By key of the field of the service. The others stay empty.
    #[serde(default)]
    pub values: Fills,
}

/// When the actions of a step are done, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "WorkflowMoment")]
pub enum Moment {
    Enter,
    During,
    Exit,
}

impl Moment {
    pub const ALL: [Self; 3] = [Self::Enter, Self::During, Self::Exit];

    /// As it is told.
    pub fn name(self) -> &'static str {
        match self {
            Self::Enter => "enter",
            Self::During => "during",
            Self::Exit => "exit",
        }
    }

    /// Name of the list among the settings of a step.
    pub fn list(self) -> &'static str {
        match self {
            Self::Enter => "actions",
            Self::During => "timed_actions",
            Self::Exit => "exit_actions",
        }
    }
}

impl TryFrom<String> for Moment {
    type Error = String;

    fn try_from(name: String) -> std::result::Result<Self, String> {
        let mut all = Self::ALL.into_iter();
        all.find(|one| one.name() == name).ok_or(name)
    }
}

/// Where an action is among those of a workflow.
#[derive(Clone, Copy, Debug)]
pub struct Spot<'a> {
    pub step: &'a Step,
    pub moment: Moment,
    pub rank: usize,
}

/// Another action whose record, or result, is asked for.
#[derive(Debug, PartialEq, Eq)]
pub enum Maker<'a> {
    /// With the type of the records that it makes, or the service that gives the result.
    Before(&'a str),
    /// It may be done before, but this one never is after it.
    After,
}

impl Action {
    /// The type of record that it works on.
    pub fn object(&self) -> Option<&str> {
        self.context.get("object").map(String::as_str)
    }

    /// Key of the module that has its service, if this is an outside one: it is called
    /// last, once the passage is saved.
    pub fn leaves_to(&self) -> Option<&str> {
        self.served_by().filter(|_| !self.computes())
    }

    /// Key of the module that has its service, outside or written in Rust.
    pub fn served_by(&self) -> Option<&str> {
        crm_schemas::module_of(&self.service)
    }

    /// Whether its service is written in Rust: what it gives is for the actions that come
    /// after. See [`crate::results`].
    pub fn computes(&self) -> bool {
        crm_services::is_rust(&self.service)
    }

    /// The type of record that it adds.
    pub fn makes(&self) -> Option<&str> {
        self.object().filter(|_| self.service == CREATE)
    }

    /// The event of the tenant that it sends, by the name of its schema.
    pub fn sends(&self) -> Option<&str> {
        let event = self.context.get("event").map(String::as_str);
        event.filter(|_| self.service == SEND)
    }

    /// The automation that it starts, by its full name.
    pub fn starts(&self) -> Option<&str> {
        let automation = self.context.get("automation").map(String::as_str);
        automation.filter(|_| self.service == START)
    }

    /// Minutes after the record entered the step.
    fn delay(&self) -> i64 {
        self.after.map_or(0, |after| after.minutes())
    }

    pub fn waits(&self) -> bool {
        self.service == WAIT
    }

    /// The keys of the fields that it fills in, on its type of record.
    pub fn filled(&self) -> Vec<&str> {
        match self.makes() {
            Some(_) => self.values.keys().map(String::as_str).collect(),
            None => self
                .context
                .get("field")
                .map(String::as_str)
                .into_iter()
                .collect(),
        }
    }

    /// Whether it writes in a record that is there already.
    pub fn changes(&self) -> bool {
        self.service == ASSIGN || (self.makes().is_none() && !self.filled().is_empty())
    }

    /// The places that its values come from, and the field that is read there.
    pub fn sources(&self) -> impl Iterator<Item = (&str, Option<&str>)> {
        let read = |source| {
            copied(source).map_or((source, None), |(place, key): (&str, &str)| {
                (place, Some(key))
            })
        };
        let whole = self.values.values().filter_map(move |fill| match fill {
            Fill::Copy { source } | Fill::DaysAfter { source, .. } => Some(read(source.as_str())),
            Fill::Link { source } => Some((source.as_str(), None)),
            _ => None,
        });
        let holes = self.values.values().flat_map(composing::holes);
        // The step is no record.
        let fields = holes.filter_map(move |(_, hole)| match composing::origin(&hole.source) {
            Some(Origin::Step(_)) => None,
            _ => Some(read(hole.source.as_str())),
        });
        whole.chain(fields)
    }

    /// The fields that go to someone of a team, by key.
    pub fn shared(&self) -> impl Iterator<Item = (&str, &Sharing)> {
        self.values.iter().filter_map(|(key, fill)| match fill {
            Fill::Team(sharing) => Some((key.as_str(), sharing)),
            _ => None,
        })
    }

    /// What someone has is counted there when this value goes to them: the type of the
    /// records, and their field. `None` if it is written in no record.
    pub fn counted<'a>(&'a self, key: &'a str) -> Option<(&'a str, &'a str)> {
        let object = self.object()?;
        if self.makes().is_some() {
            return Some((object, key));
        }
        if self.service == ASSIGN {
            return Some((object, IN_CHARGE.key));
        }
        let field = self.filled().first().copied()?;
        Some((object, field))
    }

    /// The guards that say which records count, when someone of a team is chosen.
    fn counts(&self) -> impl Iterator<Item = (String, &str)> {
        self.shared().filter_map(|(key, sharing)| {
            let guard = sharing.guard.as_deref()?;
            Some((format!("values.{key}.guard"), guard))
        })
    }

    /// The guards that choose a text, each with where it is.
    fn guards(&self) -> impl Iterator<Item = (String, &str)> {
        self.values.iter().flat_map(|(key, fill)| {
            let cases = match fill {
                Fill::Cases { cases, .. } => cases.as_slice(),
                _ => &[],
            };
            let cases = cases.iter().enumerate();
            cases.map(move |(rank, case)| {
                let path = format!("values.{key}.cases[{rank}].guard");
                (path, case.guard.as_str())
            })
        })
    }

    /// Cleans it up, and tells what could never work.
    pub fn clean(&mut self, path: &str, moment: Moment, wrong: &mut Wrongs) {
        if let Err(error) = check_key(&self.key) {
            wrong.add(error.on(format!("{path}.key")));
        }
        if self.service.is_empty() {
            wrong.add(Error::invalid(Common::Required).on(format!("{path}.service")));
        }
        if self.guard.as_deref() == Some("") {
            self.guard = None;
        }
        self.find_first &= self.service == CREATE;
        if moment == Moment::During {
            let after = self.after.unwrap_or(Delay {
                amount: None,
                unit: Unit::Day,
            });
            if let Err(error) = after.validate(&format!("{path}.after")) {
                wrong.add(error);
            }
        } else {
            self.after = None;
        }
        for (key, fill) in &mut self.values {
            if let Fill::Team(sharing) = fill {
                sharing.guard.take_if(|guard| guard.is_empty());
                if sharing.most == Some(0) {
                    let at = format!("{path}.values.{key}.most");
                    wrong.add(Error::invalid(Common::Required).on(at));
                }
            }
            if let Err(error) = composing::clean(fill) {
                wrong.add(error.within(&format!("{path}.values.{key}")));
            }
        }
        // What is empty is not filled in.
        self.values.retain(|_, fill| !is_empty(fill));
        for (key, fill) in &self.values {
            let refused = match fill {
                Fill::Date { days, .. } | Fill::DaysAfter { days, .. } if *days > MAX_DAYS => {
                    Error::invalid(Reason::TooManyDays { max: MAX_DAYS })
                }
                // It is still there.
                Fill::Date {
                    since: Since::Left, ..
                } if moment != Moment::Exit => Error::invalid(Reason::UnsuitedSource),
                Fill::Copy { source } | Fill::Link { source } | Fill::DaysAfter { source, .. }
                    if source.is_empty() =>
                {
                    Error::invalid(Common::Required)
                }
                Fill::Cases { .. } => {
                    if let Err(error) = composing::check_complete(fill) {
                        wrong.add(error.within(&format!("{path}.values.{key}")));
                    }
                    continue;
                }
                _ => continue,
            };
            wrong.add(refused.on(format!("{path}.values.{key}")));
        }
    }
}

/// The service that adds a record.
pub const CREATE: &str = "crm:create_record";
/// The one that sends an event of the tenant.
const SEND: &str = "crm:send_event";
/// The one that starts an automation.
const START: &str = "crm:start_automation";
const WAIT: &str = "crm:wait";
/// The one that puts someone in charge.
const ASSIGN: &str = "crm:assign_owner";

fn is_empty(fill: &Fill) -> bool {
    match fill {
        Fill::Constant { value } => match value {
            serde_json::Value::Null => true,
            serde_json::Value::String(text) => text.trim().is_empty(),
            serde_json::Value::Array(items) => items.is_empty(),
            _ => false,
        },
        Fill::Text { text } => text.is_empty(),
        _ => false,
    }
}

/// Either an event or a button. With neither, the record advances by itself, as soon as
/// the records of the workflow are as expected.
///
/// Those of a step that are about the same event are its cases, and so are the buttons with
/// the same key: they are tried in their order, and the first one whose condition is met
/// tells where the record goes. See [`Step::cases`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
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
    /// Where the event finds the record that it has advance, as for a start: by type of the
    /// record that it comes from, `record` or `record.<relation>`. Here it can also be an
    /// event of the CRM, that only comes from one type. Without any, nor [`Self::matches`],
    /// the event is about the record itself. The same for all the cases of an event, and
    /// like the next one not kept when there is none: older versions stay the same.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(optional, as = "Option<BTreeMap<String, String>>")]
    pub follows: BTreeMap<String, String>,
    /// The same by a value, for an event that the tenant made: it can come from no record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub matches: Option<Match>,
    /// What the records of the workflow must be. Not kept when there is none: the
    /// versions made before it existed stay the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub records: Option<Records>,
    /// What people read as long as it does not.
    #[serde(default)]
    pub otherwise: Option<Labels>,
    /// Key of the step that it leads to.
    pub to: String,
}

/// A field of an event, and the one of the record with the same value. No two records can
/// have the same one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WorkflowMatch")]
pub struct Match {
    /// Key of an information of the event, as in the guards.
    pub field: String,
    /// The same of the record.
    pub to: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WorkflowButton")]
pub struct Button {
    /// Among those of the step, for a button that can lead to several steps: each
    /// transition with the same one is a case of this button, that is as in the first one.
    /// Not kept when it is alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub key: Option<String>,
    pub labels: Labels,
    /// Asks « Are you sure? » first.
    #[serde(default)]
    pub confirm: bool,
    /// What it asks then, as a text with holes. Like the next one, not kept when there is
    /// none: the versions made before it existed stay the same.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Composed>")]
    pub question: Composed,
    /// The roles that it is for, instead of those that can change the record.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<Uuid>>")]
    pub roles: Vec<Uuid>,
    /// The fields of the record that it has people fill in first, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<Asked>>")]
    pub asks: Vec<Asked>,
}

/// What is expected of the records that a workflow made for the one that follows it, or
/// that people added there. Those that are archived do not count. How many there are, or
/// what they add up to: at least one of them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WorkflowRecords")]
pub struct Records {
    /// Their type.
    pub object: String,
    /// Key of the guard that tells which ones count. All of them without any.
    #[serde(default)]
    pub filter: Option<String>,
    #[serde(default)]
    pub count: Option<Count>,
    #[serde(default)]
    pub total: Option<Total>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WorkflowCount")]
pub struct Count {
    pub quantity: Quantity,
    /// Only with [`Quantity::AtLeast`].
    #[serde(default)]
    pub least: Option<u32>,
    /// Key of the guard that they meet.
    pub guard: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "WorkflowQuantity")]
pub enum Quantity {
    /// There is at least one.
    All,
    None,
    AtLeast,
}

/// The sum of a field. A record where it is empty adds nothing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WorkflowTotal")]
pub struct Total {
    /// Key of an information of these records, as in the guards.
    pub field: String,
    pub is: Bound,
    /// Never empty once it is saved.
    pub value: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "WorkflowBound")]
pub enum Bound {
    AtLeast,
    Above,
    Equal,
    Below,
    AtMost,
}

impl Bound {
    pub fn sql(self) -> &'static str {
        match self {
            Self::AtLeast => ">=",
            Self::Above => ">",
            Self::Equal => "=",
            Self::Below => "<",
            Self::AtMost => "<=",
        }
    }
}

impl Count {
    /// Whether this is so for `met` records among `all`.
    pub fn is_met(&self, met: i64, all: i64) -> bool {
        match self.quantity {
            Quantity::All => all > 0 && met == all,
            Quantity::None => met == 0,
            Quantity::AtLeast => met >= self.least.unwrap_or(1).into(),
        }
    }
}

/// A guard that a workflow relies on.
#[derive(Debug, PartialEq)]
pub struct Relied<'a> {
    /// Where it is.
    pub path: String,
    /// Type of the records that it is about. None for those that follow the workflow.
    pub object: Option<&'a str>,
    /// Rank of the start that it is the condition of.
    pub start: Option<usize>,
    /// The way out that it is the condition of: it also knows the event that arrives.
    pub way: Option<&'a Transition>,
    pub key: &'a str,
}

/// An event that something waits for.
pub struct Awaited<'a> {
    /// Where the start or the way out is.
    pub path: String,
    pub event: &'a str,
    pub change: Option<&'a Change>,
    pub follows: &'a BTreeMap<String, String>,
    pub matches: Option<&'a Match>,
}

impl<'a> Awaited<'a> {
    /// The type of the record that an event of the CRM comes from, when it is not the one
    /// that follows the workflow.
    pub fn source(&self) -> Option<&'a str> {
        source(self.event, self.follows)
    }
}

fn source<'a>(event: &str, follows: &'a BTreeMap<String, String>) -> Option<&'a str> {
    let from = follows.keys().next().map(String::as_str);
    from.filter(|_| crm_schemas::key_of(event).is_none())
}

impl Definition {
    /// Cleans the names up, and refuses what could never work. The fields are told
    /// from the definition.
    pub fn validated(self, reference: Language) -> Result<Self> {
        let mut wrong = Wrongs::default();
        let cleaned = self.cleaned(reference, &mut wrong);
        wrong.first().map(|()| cleaned)
    }

    /// The same, with all that is refused.
    pub fn cleaned(mut self, reference: Language, wrong: &mut Wrongs) -> Self {
        if self.starts.is_empty() {
            wrong.add(Error::invalid(Reason::StartMissing).on("starts"));
        }
        for (place, start) in self.starts.iter_mut().enumerate() {
            start.clean(&format!("starts[{place}]"), wrong);
        }
        if self.steps.is_empty() {
            wrong.add(Error::invalid(Reason::StepMissing).on("steps"));
        }
        let mut keys: Vec<String> = Vec::new();
        let mut made = BTreeSet::new();
        for (place, step) in self.steps.iter_mut().enumerate() {
            let path = format!("steps[{place}]");
            if let Err(error) = check_key(&step.key) {
                wrong.add(error.on(format!("{path}.key")));
            }
            if keys.contains(&step.key) {
                let key = step.key.clone();
                let refused = Error::conflict(Reason::StepKeyTaken { key });
                wrong.add(refused.on(format!("{path}.key")));
            }
            keys.push(step.key.clone());
            tidy(
                &mut step.labels,
                &format!("{path}.labels"),
                reference,
                wrong,
            );
            let mut known = BTreeSet::new();
            step.fields.retain(|field| known.insert(field.clone()));
            for moment in Moment::ALL {
                for (rank, action) in step.list_mut(moment).iter_mut().enumerate() {
                    let path = format!("{path}.{}[{rank}]", moment.list());
                    action.clean(&path, moment, wrong);
                    if !made.insert(action.key.clone()) {
                        let key = action.key.clone();
                        let refused = Error::conflict(Reason::ActionKeyTaken { key });
                        wrong.add(refused.on(format!("{path}.key")));
                    }
                }
            }
        }
        // Nobody knows where a way with a wrong step leads.
        let mut astray = false;
        for (place, step) in self.steps.iter_mut().enumerate() {
            for (rank, transition) in step.transitions.iter_mut().enumerate() {
                let path = format!("steps[{place}].transitions[{rank}]");
                transition.clean(&path, reference, wrong);
                // By itself, it would go round without end.
                let round = transition.to == step.key && transition.is_automatic();
                if round || !keys.contains(&transition.to) {
                    wrong.add(Error::invalid(Reason::NoSuchStep).on(format!("{path}.to")));
                    astray = true;
                }
            }
            step.settle(&format!("steps[{place}]"), reference, wrong);
            if let (true, Some(_)) = (step.is_end(), step.timed_actions.first()) {
                let path = format!("steps[{place}].timed_actions[0].after.amount");
                wrong.add(Error::invalid(Reason::NothingLater).on(path));
            }
            if let Some(one) = &step.expiration {
                let path = format!("steps[{place}].expiration");
                let counted = one.after.validate(&format!("{path}.after"));
                let is_counted = counted.is_ok();
                if let Err(error) = counted {
                    wrong.add(error);
                }
                if one.to.is_empty() {
                    wrong.add(Error::invalid(Common::Required).on(format!("{path}.to")));
                    astray = true;
                } else if one.to == step.key || !keys.contains(&one.to) {
                    wrong.add(Error::invalid(Reason::NoSuchStep).on(format!("{path}.to")));
                    astray = true;
                }
                let never = |action: &Action| action.delay() > one.after.minutes();
                if let Some(rank) = step.timed_actions.iter().position(never)
                    && is_counted
                {
                    let path = format!("steps[{place}].timed_actions[{rank}].after.amount");
                    wrong.add(Error::invalid(Reason::AfterExpiration).on(path));
                }
            }
            if let Some(normal) = &step.normal {
                let path = format!("steps[{place}].normal");
                let expires = step.expiration.as_ref().map(|one| one.after);
                let expires = expires.filter(|after| after.amount.is_some());
                if step.is_end() {
                    let path = format!("{path}.amount");
                    wrong.add(Error::invalid(Reason::NeverLate).on(path));
                } else if let Err(error) = normal.validate(&path) {
                    wrong.add(error);
                } else if expires.is_some_and(|after| normal.minutes() > after.minutes()) {
                    let path = format!("{path}.amount");
                    wrong.add(Error::invalid(Reason::NormalAfterExpiration).on(path));
                }
            }
        }
        if !astray {
            let reached = self.reached();
            let steps = self.steps.iter().enumerate();
            let lost = steps.filter(|(_, step)| !reached.contains(step.key.as_str()));
            for (place, step) in lost {
                let name = step.labels.clone();
                let refused = Error::invalid(Reason::StepOutOfReach { name });
                wrong.add(refused.on(format!("steps[{place}]")));
            }
        }
        self
    }

    /// Keys of the steps that something leads to, from the first one.
    fn reached(&self) -> BTreeSet<&str> {
        let first = self.steps.first();
        self.reached_from(first.map(|step| step.key.as_str()).into_iter().collect())
    }

    /// Keys of these steps, and of those that something leads to from there.
    fn reached_from<'a>(&'a self, mut next: Vec<&'a str>) -> BTreeSet<&'a str> {
        let mut reached = BTreeSet::new();
        while let Some(key) = next.pop() {
            if reached.insert(key) {
                next.extend(self.step(key).into_iter().flat_map(Step::next));
            }
        }
        reached
    }

    pub fn step(&self, key: &str) -> Option<&Step> {
        self.steps.iter().find(|step| step.key == key)
    }

    /// Every guard.
    pub fn guards(&self) -> impl Iterator<Item = Relied<'_>> {
        let starts = self.starts.iter().enumerate();
        let starts = starts.filter_map(|(place, start)| {
            Some((
                (Some(place), None),
                format!("starts[{place}].guard"),
                start.guard.as_deref()?,
            ))
        });
        let transitions = self.transitions().filter_map(|(path, transition)| {
            Some((
                (None, Some(transition)),
                format!("{path}.guard"),
                transition.guard.as_deref()?,
            ))
        });
        let actions = self.actions().flat_map(|(path, _, action)| {
            let own = action.guard.as_deref().map(|key| ("guard".to_owned(), key));
            let all = own.into_iter().chain(action.guards());
            all.map(move |(place, key)| ((None, None), format!("{path}.{place}"), key))
        });
        let own = starts.chain(transitions).chain(actions);
        let own = own.map(|((start, way), path, key)| Relied {
            path,
            object: None,
            start,
            way,
            key,
        });
        let counts = self.actions().flat_map(|(path, _, action)| {
            action.counts().map(move |(place, key)| Relied {
                path: format!("{path}.{place}"),
                object: action.object(),
                start: None,
                way: None,
                key,
            })
        });
        own.chain(counts)
            .chain(self.records().flat_map(|(path, records)| {
                let filter = records.filter.as_deref().map(|key| ("filter", key));
                let count = records.count.as_ref();
                let count = count.map(|count| ("count.guard", count.guard.as_str()));
                filter
                    .into_iter()
                    .chain(count)
                    .map(move |(place, key)| Relied {
                        path: format!("{path}.{place}"),
                        object: Some(&records.object),
                        start: None,
                        way: None,
                        key,
                    })
            }))
    }

    /// What is expected of the records of the workflow, each with where it is.
    pub fn records(&self) -> impl Iterator<Item = (String, &Records)> {
        self.transitions().filter_map(|(path, transition)| {
            Some((format!("{path}.records"), transition.records.as_ref()?))
        })
    }

    /// How someone is chosen in a team, each time that it is.
    pub fn shared(&self) -> impl Iterator<Item = &Sharing> {
        self.actions()
            .flat_map(|(.., action)| action.shared().map(|(_, sharing)| sharing))
    }

    /// Every action, with where it is.
    pub fn actions(&self) -> impl Iterator<Item = (String, Spot<'_>, &Action)> {
        let steps = self.steps.iter().enumerate();
        steps.flat_map(|(place, step)| {
            Moment::ALL.into_iter().flat_map(move |moment| {
                let actions = step.list(moment).iter().enumerate();
                actions.map(move |(rank, action)| {
                    let path = format!("steps[{place}].{}[{rank}]", moment.list());
                    (path, Spot { step, moment, rank }, action)
                })
            })
        })
    }

    /// The action with this key, as the one at this spot knows it. `None` if it makes no
    /// record, or is not there.
    pub fn maker(&self, key: &str, spot: Spot<'_>) -> Option<Maker<'_>> {
        let mut actions = self.actions();
        let (_, there, action) = actions.find(|(_, _, action)| action.key == key)?;
        let object = action.makes()?;
        Some(match self.is_before(&there, &spot) {
            true => Maker::Before(object),
            false => Maker::After,
        })
    }

    /// The same for what a service written in Rust gives, with the name of this one. `None` if
    /// it gives nothing that is known there: a record that leaves a step takes none of it along,
    /// unless everything is remembered.
    pub fn computer(&self, key: &str, spot: Spot<'_>) -> Option<Maker<'_>> {
        let mut actions = self.actions();
        let (_, there, action) = actions.find(|(_, _, action)| action.key == key)?;
        if !action.computes() || (there.step.key != spot.step.key && !self.remembers) {
            return None;
        }
        Some(match self.is_before(&there, &spot) {
            true => Maker::Before(&action.service),
            false => Maker::After,
        })
    }

    fn is_before(&self, there: &Spot<'_>, spot: &Spot<'_>) -> bool {
        if there.step.key == spot.step.key {
            let when = |one: &Spot<'_>| (one.moment, one.step.turn(one.moment, one.rank));
            return when(there) < when(spot);
        }
        let reached = self.reached_from(there.step.next().collect());
        reached.contains(spot.step.key.as_str())
    }

    /// The events that can have the actions of a spot done.
    pub fn events_to(&self, spot: Spot<'_>) -> impl Iterator<Item = &str> {
        let first = self
            .steps
            .first()
            .is_some_and(|first| first.key == spot.step.key);
        let enters = spot.moment == Moment::Enter;
        let knows = enters && first || self.remembers;
        let starts = self.starts.iter().filter(move |_| knows);
        let ways = self.steps.iter().flat_map(move |from| {
            let ways = from.transitions.iter();
            ways.filter(move |way| match spot.moment {
                Moment::Enter => way.to == spot.step.key,
                // Nothing but time has them done.
                Moment::During => false,
                Moment::Exit => from.key == spot.step.key,
            })
        });
        starts
            .map(|start| start.event.as_str())
            .chain(ways.filter_map(|way| way.event.as_deref()))
    }

    /// Keys of the events of the tenant that lead a record there, or out of it, when they have
    /// the actions of a spot done.
    pub fn arriving(&self, spot: Spot<'_>) -> impl Iterator<Item = &str> {
        let ways = self.steps.iter().flat_map(move |from| {
            let ways = from.transitions.iter();
            ways.filter(move |way| match spot.moment {
                Moment::Enter => way.to == spot.step.key,
                Moment::During => false,
                Moment::Exit => from.key == spot.step.key,
            })
        });
        ways.filter_map(|way| crm_schemas::key_of(way.event.as_deref()?))
    }

    /// Every button, with where it is.
    pub fn buttons(&self) -> impl Iterator<Item = (String, &Button)> {
        self.transitions().filter_map(|(path, transition)| {
            Some((format!("{path}.button"), transition.button.as_ref()?))
        })
    }

    /// Everything that something waits for.
    pub fn awaited(&self) -> impl Iterator<Item = Awaited<'_>> {
        let starts = self.starts.iter().enumerate();
        let starts = starts.map(|(place, start)| Awaited {
            path: format!("starts[{place}]"),
            event: &start.event,
            change: start.change.as_ref(),
            follows: &start.follows,
            matches: None,
        });
        starts.chain(self.transitions().filter_map(|(path, way)| {
            Some(Awaited {
                path,
                event: way.event.as_deref()?,
                change: way.change.as_ref(),
                follows: &way.follows,
                matches: way.matches.as_ref(),
            })
        }))
    }

    /// Every event, with where it is.
    pub fn events(&self) -> impl Iterator<Item = (String, &str)> {
        let all = self.awaited();
        all.map(|one| (format!("{}.event", one.path), one.event))
    }

    /// Every change that something waits for.
    pub fn changes(&self) -> impl Iterator<Item = (Awaited<'_>, &Change)> {
        self.awaited().filter_map(|one| {
            let change = one.change?;
            Some((one, change))
        })
    }

    /// Every field that it relies on, of the record that follows it: those of its steps,
    /// those that its buttons ask for, then those whose change it waits for.
    pub fn information(&self) -> impl Iterator<Item = &str> {
        let steps = self.fields().map(|(_, field)| field);
        let changes = self.changes().filter(|(one, _)| one.source().is_none());
        let buttons = self.buttons().flat_map(|(_, button)| &button.asks);
        let asked = buttons.map(|one| one.field.as_str());
        steps
            .chain(asked)
            .chain(changes.map(|(_, change)| change.field.as_str()))
    }

    /// Every field of a step, with where it is.
    pub fn fields(&self) -> impl Iterator<Item = (String, &str)> {
        self.steps.iter().enumerate().flat_map(|(place, step)| {
            let fields = step.fields.iter().enumerate();
            fields.map(move |(rank, key)| (format!("steps[{place}].fields[{rank}]"), key.as_str()))
        })
    }

    /// Every way out, with where it is.
    pub fn transitions(&self) -> impl Iterator<Item = (String, &Transition)> {
        self.steps.iter().enumerate().flat_map(|(place, step)| {
            let transitions = step.transitions.iter().enumerate();
            transitions.map(move |(rank, one)| (format!("steps[{place}].transitions[{rank}]"), one))
        })
    }
}

impl Step {
    /// Keys of the steps that it leads to.
    pub fn next(&self) -> impl Iterator<Item = &str> {
        let ways = self.transitions.iter().map(|one| one.to.as_str());
        ways.chain(self.expiration.iter().map(|one| one.to.as_str()))
    }

    /// Nothing leads out of it: the workflow is over there.
    pub fn is_end(&self) -> bool {
        self.transitions.is_empty() && self.expiration.is_none()
    }

    /// The ranks of the cases of what happens in the one with this rank, in the order that
    /// they are tried.
    pub fn cases(&self, rank: usize) -> Vec<usize> {
        let Some(one) = self.transitions.get(rank) else {
            return Vec::new();
        };
        let all = self.transitions.iter().enumerate();
        all.filter(|(other, way)| *other == rank || one.is_with(way))
            .map(|(other, _)| other)
            .collect()
    }

    /// The first one of them.
    pub fn lead(&self, rank: usize) -> usize {
        self.cases(rank).first().copied().unwrap_or(rank)
    }

    /// Refuses a case after which nothing is tried, unless it is the last one, and has those
    /// of a button tell the same of it.
    fn settle(&mut self, path: &str, reference: Language, wrong: &mut Wrongs) {
        for rank in 0..self.transitions.len() {
            let cases = self.cases(rank);
            if cases[0] != rank {
                continue;
            }
            // An event finds the record once, whatever its cases.
            let first = &self.transitions[rank];
            let (follows, matches) = (first.follows.clone(), first.matches.clone());
            for other in &cases[1..] {
                let other = &mut self.transitions[*other];
                other.follows.clone_from(&follows);
                other.matches.clone_from(&matches);
            }
            let always = |rank: &usize| self.transitions[*rank].is_plain();
            let place = cases.iter().position(always);
            if let Some(place) = place.filter(|place| place + 1 < cases.len()) {
                let refused = Error::invalid(Reason::ConditionMissing);
                let rank = cases[place];
                wrong.add(refused.on(format!("{path}.transitions[{rank}].guard")));
            }
            let Some(mut button) = self.transitions[rank].button.clone() else {
                continue;
            };
            if cases.len() == 1 {
                button.key = None;
            }
            // People wonder why a button does nothing. The records that are missing are told
            // anyway.
            let typed = cases.iter().find_map(|rank| {
                let one = self.transitions[*rank].otherwise.as_ref();
                one.filter(|one| has_text(one))
            });
            let guarded = |rank: &usize| self.transitions[*rank].guard.is_some();
            let asks = typed.is_some() || cases.iter().any(guarded);
            let otherwise = match place.is_none() && asks {
                true => {
                    let mut labels = typed.cloned().unwrap_or_default();
                    let path = format!("{path}.transitions[{rank}].otherwise");
                    tidy(&mut labels, &path, reference, wrong);
                    Some(labels)
                }
                false => None,
            };
            for rank in cases {
                let one = &mut self.transitions[rank];
                one.button = Some(button.clone());
                one.otherwise.clone_from(&otherwise);
            }
        }
    }

    /// What is done then.
    pub fn list(&self, moment: Moment) -> &[Action] {
        match moment {
            Moment::Enter => &self.actions,
            Moment::During => &self.timed_actions,
            Moment::Exit => &self.exit_actions,
        }
    }

    pub fn list_mut(&mut self, moment: Moment) -> &mut Vec<Action> {
        match moment {
            Moment::Enter => &mut self.actions,
            Moment::During => &mut self.timed_actions,
            Moment::Exit => &mut self.exit_actions,
        }
    }

    /// The ranks of what it does during it, in the order that people see: that of time.
    pub fn in_time(&self) -> Vec<usize> {
        let mut ranks: Vec<usize> = (0..self.timed_actions.len()).collect();
        ranks.sort_by_key(|rank| self.timed_actions[*rank].delay());
        ranks
    }

    /// Place of an action among those of the same moment, as they are done. From 0.
    pub fn turn(&self, moment: Moment, rank: usize) -> usize {
        match moment {
            Moment::During => {
                let turn = self.in_time().iter().position(|one| *one == rank);
                turn.unwrap_or(rank)
            }
            Moment::Enter | Moment::Exit => rank,
        }
    }
}

impl Start {
    pub fn clean(&mut self, path: &str, wrong: &mut Wrongs) {
        if self.event.is_empty() {
            wrong.add(Error::invalid(Common::Required).on(format!("{path}.event")));
        }
        if let Some(change) = &mut self.change {
            change.clean(&format!("{path}.change"), wrong);
        }
        // Any other event names the records that it is about.
        if crm_schemas::key_of(&self.event).is_none() {
            self.follows.clear();
        }
    }
}

impl Change {
    fn clean(&mut self, path: &str, wrong: &mut Wrongs) {
        if self.field.is_empty() {
            wrong.add(Error::invalid(Common::Required).on(format!("{path}.field")));
        }
        for value in [&mut self.from, &mut self.to] {
            if let Some(Value::String(text)) = value {
                *text = text.trim().to_owned();
            }
            *value = value.take().filter(|one| !one.is_null() && *one != "");
        }
        if self.from.is_some() && self.from == self.to {
            wrong.add(Error::invalid(Reason::SameValue).on(format!("{path}.to")));
        }
    }
}

impl Records {
    fn clean(&mut self, path: &str, wrong: &mut Wrongs) {
        let mut required =
            |place: &str| wrong.add(Error::invalid(Common::Required).on(format!("{path}.{place}")));
        if self.object.is_empty() {
            required("object");
        }
        self.filter = self.filter.take().filter(|key| !key.is_empty());
        if self.count.is_none() && self.total.is_none() {
            required("count.quantity");
        }
        if let Some(count) = &mut self.count {
            if count.quantity != Quantity::AtLeast {
                count.least = None;
            } else if !count.least.is_some_and(|least| least > 0) {
                required("count.least");
            }
            if count.guard.is_empty() {
                required("count.guard");
            }
        }
        if let Some(total) = &self.total {
            if total.field.is_empty() {
                required("total.field");
            }
            if total.value.is_none() {
                required("total.value");
            }
        }
    }
}

impl Transition {
    /// Nobody does anything: the record advances once those of the workflow are ready.
    pub fn is_automatic(&self) -> bool {
        self.event.is_none() && self.button.is_none()
    }

    /// It expects nothing more than what happens.
    pub fn is_plain(&self) -> bool {
        self.guard.is_none() && self.change.is_none() && self.records.is_none()
    }

    /// Whether the event says where the record that advances is, rather than being about it.
    pub fn aims(&self) -> bool {
        !self.follows.is_empty() || self.matches.is_some()
    }

    /// See [`Awaited::source`].
    pub fn source(&self) -> Option<&str> {
        source(self.event.as_deref()?, &self.follows)
    }

    /// Whether the same thing happens in both.
    fn is_with(&self, other: &Self) -> bool {
        match (&self.button, &other.button) {
            (Some(one), Some(other)) => one.key.is_some() && one.key == other.key,
            (None, None) => self.event == other.event,
            _ => false,
        }
    }

    fn clean(&mut self, path: &str, reference: Language, wrong: &mut Wrongs) {
        if self.event.as_deref() == Some("") {
            self.event = None;
        }
        match (&self.event, &mut self.button) {
            (Some(_), None) => {}
            (None, None) if self.records.is_some() => {}
            (None, Some(button)) => button.clean(&format!("{path}.button"), reference, wrong),
            _ => {
                let refused = Error::invalid(Reason::TriggerMissing);
                wrong.add(refused.on(format!("{path}.event")));
            }
        }
        match &mut self.change {
            Some(_) if self.event.is_none() => self.change = None,
            Some(change) => change.clean(&format!("{path}.change"), wrong),
            None => {}
        }
        self.find(path, wrong);
        if let Some(records) = &mut self.records {
            records.clean(&format!("{path}.records"), wrong);
        }
        // Its cases tell it together: see [`Step::settle`].
        if self.button.is_some() {
            return;
        }
        // Nobody waits for an event: nothing has to be told.
        let expects = self.guard.is_some() || self.records.is_some();
        self.otherwise = self.otherwise.take().filter(|one| expects && has_text(one));
        if let Some(labels) = &mut self.otherwise {
            tidy(labels, &format!("{path}.otherwise"), reference, wrong);
        }
    }

    /// Only keeps what this event can be found by.
    fn find(&mut self, path: &str, wrong: &mut Wrongs) {
        let Some(event) = &self.event else {
            self.follows.clear();
            self.matches = None;
            return;
        };
        if crm_schemas::key_of(event).is_none() {
            self.matches = None;
            let from = event.rsplit_once('.').map(|(from, _)| from);
            self.follows.retain(|one, _| Some(one.as_str()) == from);
            return;
        }
        let Some(one) = &self.matches else {
            return;
        };
        self.follows.clear();
        for (place, key) in [("field", &one.field), ("to", &one.to)] {
            if key.is_empty() {
                let refused = Error::invalid(Common::Required);
                wrong.add(refused.on(format!("{path}.matches.{place}")));
            }
        }
    }
}

impl Button {
    fn clean(&mut self, path: &str, reference: Language, wrong: &mut Wrongs) {
        if let Some(Err(error)) = self.key.as_deref().map(check_key) {
            wrong.add(error.on(format!("{path}.key")));
        }
        tidy(
            &mut self.labels,
            &format!("{path}.labels"),
            reference,
            wrong,
        );
        self.question.retain(|_| self.confirm);
        if let Err(error) = crm_filling::texts::clean_text(&mut self.question) {
            wrong.add(error.within(&format!("{path}.question")));
        }
        self.roles.sort();
        self.roles.dedup();
        asking::clean(&self.asks, path, wrong);
    }
}

/// A name that is refused stays as it was typed.
fn tidy(labels: &mut Labels, path: &str, reference: Language, wrong: &mut Wrongs) {
    match labels.clone().validated(path, reference) {
        Ok(tidied) => *labels = tidied,
        Err(error) => wrong.add(error),
    }
}

fn has_text(labels: &Labels) -> bool {
    labels.iter().any(|(_, text)| !text.trim().is_empty())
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
        assert_refused(
            |w| w["steps"][0]["transitions"][0]["to"] = "nowhere".into(),
            "steps[0].transitions[0].to",
            "no_such_step",
        );
        let mut again = workflow();
        again["steps"][0]["transitions"][0]["to"] = "to_prepare".into();
        let again = validated(again).map_err(|error| error.field().map(str::to_owned));
        // Nothing leads to the next one any more.
        assert_eq!(again.err().flatten().as_deref(), Some("steps[1]"));
        assert_refused(
            |w| {
                let ready = json!({ "object": "contact", "count": { "quantity": "all",
                                    "least": null, "guard": "g" }, "total": null });
                w["steps"][0]["transitions"][0] = json!({ "records": ready, "to": "to_prepare" });
            },
            "steps[0].transitions[0].to",
            "no_such_step",
        );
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
    fn an_expiration_is_a_way_out() {
        let expires = |after: Value, to: &str| json!({ "after": after, "to": to });
        let days = |amount: i64| json!({ "amount": amount, "unit": "day" });
        let mut definition = workflow();
        definition["steps"][1]["transitions"] = json!([]);
        definition["steps"][1]["expiration"] = expires(days(15), "closed");
        let definition = validated(definition).unwrap();
        assert!(!definition.steps[1].is_end());
        assert!(definition.steps[2].is_end());
        for (one, field, reason) in [
            (expires(days(0), "closed"), "after.amount", "out_of_range"),
            (expires(days(-1), "closed"), "after.amount", "out_of_range"),
            (
                expires(json!({ "amount": null, "unit": "hour" }), "closed"),
                "after.amount",
                "required",
            ),
            (expires(days(15), ""), "to", "required"),
            // An event can have a record enter its step again. Time alone never does.
            (expires(days(15), "running"), "to", "no_such_step"),
            (expires(days(15), "gone"), "to", "no_such_step"),
        ] {
            let field = format!("steps[1].expiration.{field}");
            assert_refused(
                |w| w["steps"][1]["expiration"] = one.clone(),
                &field,
                reason,
            );
        }
    }

    fn with_records(records: Value) -> impl Fn(&mut Value) {
        move |w| w["steps"][1]["transitions"][0] = json!({ "records": records, "to": "closed" })
    }

    fn count(quantity: &str, least: Value) -> Value {
        json!({ "object": "contact",
                "count": { "quantity": quantity, "least": least, "guard": "done" } })
    }

    #[test]
    fn a_condition_on_the_records_is_enough_to_advance() {
        let mut definition = workflow();
        with_records(count("all", 3.into()))(&mut definition);
        let transition = &mut definition["steps"][1]["transitions"][0];
        transition["records"]["filter"] = "".into();
        transition["change"] = json!({ "field": "status" });
        let definition = validated(definition).unwrap();
        let transition = &definition.steps[1].transitions[0];
        assert!(transition.is_automatic());
        assert_eq!(transition.change, None);
        let records = transition.records.as_ref().unwrap();
        assert_eq!(records.filter, None);
        // It says nothing for all of them.
        assert_eq!(records.count.as_ref().unwrap().least, None);
        let place = "steps[1].transitions[0].records.count.guard".to_owned();
        let expected = Relied {
            path: place,
            object: Some("contact"),
            start: None,
            way: None,
            key: "done",
        };
        assert_eq!(definition.guards().collect::<Vec<_>>(), [expected]);
        assert_eq!(definition.records().count(), 1);

        // Versions made before there was any are still the same.
        let without = serde_json::to_value(validated(workflow()).unwrap()).unwrap();
        assert_eq!(
            without["steps"][1]["transitions"][0].get("records"),
            None,
            "{without}"
        );
    }

    #[test]
    fn a_condition_on_the_records_tells_what_it_lacks() {
        let nothing = json!({ "object": "contact" });
        let mut unnamed = count("all", Value::Null);
        unnamed["object"] = "".into();
        let mut unmet = count("all", Value::Null);
        unmet["count"]["guard"] = "".into();
        let total =
            json!({ "object": "contact", "total": { "field": "", "is": "above", "value": 0 } });
        for (records, place) in [
            (unnamed, "object"),
            (nothing, "count.quantity"),
            (count("at_least", Value::Null), "count.least"),
            (count("at_least", 0.into()), "count.least"),
            (unmet, "count.guard"),
            (total, "total.field"),
        ] {
            let place = format!("steps[1].transitions[0].records.{place}");
            assert_refused(with_records(records), &place, "required");
        }
    }

    #[test]
    fn a_button_that_waits_for_records_needs_no_sentence() {
        let mut definition = workflow();
        let way = &mut definition["steps"][0]["transitions"][0];
        way["records"] = count("all", Value::Null);
        let done = validated(definition.clone()).unwrap();
        assert_eq!(done.steps[0].transitions[0].otherwise, None);
        let way = &mut definition["steps"][0]["transitions"][0];
        way["otherwise"] = json!({ "fr": " Il reste des tickets. " });
        let done = validated(definition).unwrap();
        let told = done.steps[0].transitions[0].otherwise.as_ref().unwrap();
        assert_eq!(told.get(Language::Fr), Some("Il reste des tickets."));
    }

    /// With these ways out of « À préparer ».
    fn leaving(ways: Value) -> Value {
        let mut definition = workflow();
        definition["steps"][0]["transitions"] = ways;
        definition
    }

    fn case(key: &str, name: &str, guard: Value, otherwise: Value, to: &str) -> Value {
        json!({ "button": { "key": key, "labels": { "fr": name } },
                "guard": guard, "otherwise": otherwise, "to": to })
    }

    #[test]
    fn the_cases_of_a_button_say_the_same_of_it() {
        let told = json!({ "fr": "Il manque quelque chose." });
        let definition = validated(leaving(json!([
            case("go", "Lancer", "client".into(), Value::Null, "running"),
            { "event": "account.updated", "to": "closed" },
            case("go", "Autre", "big".into(), told.clone(), "closed"),
        ])))
        .unwrap();
        let step = &definition.steps[0];
        assert_eq!(step.cases(2), [0, 2]);
        assert_eq!((step.lead(2), step.lead(1)), (0, 1));
        let (one, other) = (&step.transitions[0], &step.transitions[2]);
        assert_eq!(one.button, other.button);
        assert_eq!(one.otherwise, other.otherwise);
        assert_eq!(serde_json::to_value(&one.otherwise).unwrap(), told);

        // With « otherwise », it always does something.
        let definition = validated(leaving(json!([
            case("go", "Lancer", "client".into(), told.clone(), "running"),
            case("go", "Lancer", Value::Null, told.clone(), "closed"),
        ])))
        .unwrap();
        let ways = &definition.steps[0].transitions;
        assert!(ways.iter().all(|way| way.otherwise.is_none()));

        // A button alone has no case: it stays as before there were any.
        let alone = leaving(json!([case("go", "Lancer", Value::Null, told, "running")]));
        let definition = validated(alone).unwrap();
        let button = definition.steps[0].transitions[0].button.as_ref().unwrap();
        assert_eq!(button.key, None);
    }

    #[test]
    fn a_case_that_is_never_tried_is_refused() {
        let sentence = json!({ "fr": "Non" });
        for ways in [
            json!([
                case("go", "Lancer", Value::Null, Value::Null, "running"),
                case("go", "Lancer", "client".into(), sentence.clone(), "closed"),
            ]),
            json!([
                { "event": "account.updated", "to": "running" },
                { "event": "account.updated", "guard": "client", "to": "closed" },
            ]),
        ] {
            assert_refused(
                |w| *w = leaving(ways.clone()),
                "steps[0].transitions[0].guard",
                "condition_missing",
            );
        }
        assert_refused(
            |w| {
                *w = leaving(json!([case(
                    "No way",
                    "Lancer",
                    Value::Null,
                    Value::Null,
                    "running"
                )]))
            },
            "steps[0].transitions[0].button.key",
            "key_format",
        );
        // Two buttons are never the cases of each other.
        let button = json!({ "button": { "labels": { "fr": "Lancer" } }, "to": "running" });
        let definition = validated(leaving(json!([button, button]))).unwrap();
        assert_eq!(definition.steps[0].cases(1), [1]);
    }

    #[test]
    fn all_of_no_record_is_not_enough() {
        let of = |quantity, least| Count {
            quantity,
            least,
            guard: "done".to_owned(),
        };
        for (count, met, all, expected) in [
            (of(Quantity::All, None), 0, 0, false),
            (of(Quantity::All, None), 2, 3, false),
            (of(Quantity::All, None), 3, 3, true),
            (of(Quantity::None, None), 0, 0, true),
            (of(Quantity::None, None), 0, 3, true),
            (of(Quantity::None, None), 1, 3, false),
            (of(Quantity::AtLeast, Some(2)), 1, 3, false),
            (of(Quantity::AtLeast, Some(2)), 2, 3, true),
        ] {
            assert_eq!(count.is_met(met, all), expected, "{count:?} {met}/{all}");
        }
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

    fn action(key: &str, values: Value) -> Value {
        json!({ "key": key, "service": CREATE, "context": { "object": "contact" },
                "values": values })
    }

    #[test]
    fn a_step_without_action_is_kept_as_before() {
        let kept = serde_json::to_value(validated(workflow()).unwrap()).unwrap();
        assert_eq!(kept["steps"][0]["actions"], json!([]));
        assert_eq!(kept["steps"][0].get("exit_actions"), None);
    }

    #[test]
    fn what_an_action_lacks_is_told() {
        let with = |list: &str, action: Value| {
            let list = list.to_owned();
            move |w: &mut Value| w["steps"][1][&list] = json!([action])
        };
        assert_refused(
            with("actions", action("Une livraison", json!({}))),
            "steps[1].actions[0].key",
            "key_format",
        );
        for (values, reason) in [
            (
                json!({ "due": { "mode": "date", "days": 3651, "since": "entered" } }),
                "too_many_days",
            ),
            (
                json!({ "due": { "mode": "date", "days": 3, "since": "left" } }),
                "unsuited_source",
            ),
            (
                json!({ "due": { "mode": "copy", "source": "" } }),
                "required",
            ),
        ] {
            assert_refused(
                with("actions", action("one", values)),
                "steps[1].actions[0].values.due",
                reason,
            );
        }
        assert_refused(
            |w| {
                w["steps"][0]["actions"] = json!([action("one", json!({}))]);
                w["steps"][1]["exit_actions"] = json!([action("one", json!({}))]);
            },
            "steps[1].exit_actions[0].key",
            "action_key_taken",
        );
        let mut left = workflow();
        let values = json!({ "due": { "mode": "date", "days": 0, "since": "left" },
                             "name": { "mode": "constant", "value": " " } });
        left["steps"][1]["exit_actions"] = json!([action("one", values)]);
        let left = validated(left).unwrap();
        assert_eq!(left.steps[1].exit_actions[0].values.len(), 1);
    }

    #[test]
    fn what_a_step_does_later_follows_the_order_of_time() {
        let timed = |key: &str, amount: i64, unit: &str| {
            let mut timed = action(key, json!({}));
            timed["after"] = json!({ "amount": amount, "unit": unit });
            timed
        };
        let set = |actions: Value| {
            move |w: &mut Value| {
                w["steps"][1]["timed_actions"] = actions.clone();
                let after = json!({ "amount": 2, "unit": "day" });
                w["steps"][1]["expiration"] = json!({ "after": after, "to": "closed" });
            }
        };
        let mut definition = workflow();
        set(json!([
            timed("late", 48, "hour"),
            timed("first", 90, "minute"),
            timed("same", 2, "day"),
        ]))(&mut definition);
        definition["steps"][1]["actions"] = json!([action("enters", json!({}))]);
        definition["steps"][1]["exit_actions"] = json!([action("leaves", json!({}))]);
        let definition = validated(definition).unwrap();
        let step = &definition.steps[1];
        assert_eq!(step.in_time(), [1, 0, 2]);
        assert_eq!(step.turn(Moment::During, 0), 1);
        let spot = |moment, rank| Spot { step, moment, rank };
        let before = Some(Maker::Before("contact"));
        for (key, at, expected) in [
            ("first", spot(Moment::During, 0), &before),
            ("late", spot(Moment::During, 1), &Some(Maker::After)),
            ("late", spot(Moment::During, 2), &before),
            ("enters", spot(Moment::During, 1), &before),
            ("leaves", spot(Moment::During, 2), &Some(Maker::After)),
            ("late", spot(Moment::Enter, 0), &Some(Maker::After)),
            ("late", spot(Moment::Exit, 0), &before),
        ] {
            assert_eq!(definition.maker(key, at), *expected, "{key} {at:?}");
        }
        assert_eq!(definition.events_to(spot(Moment::During, 0)).count(), 0);

        for (actions, rank, reason) in [
            (json!([action("a", json!({}))]), 0, "required"),
            (json!([timed("a", 0, "day")]), 0, "out_of_range"),
            (json!([timed("a", -2, "hour")]), 0, "out_of_range"),
            (
                json!([timed("a", 2, "day"), timed("b", 49, "hour")]),
                1,
                "after_expiration",
            ),
        ] {
            let field = format!("steps[1].timed_actions[{rank}].after.amount");
            assert_refused(set(actions), &field, reason);
        }
        // The workflow is over there.
        assert_refused(
            |w| w["steps"][2]["timed_actions"] = json!([timed("a", 1, "day")]),
            "steps[2].timed_actions[0].after.amount",
            "nothing_later",
        );
    }

    #[test]
    fn an_action_only_knows_those_done_before_it() {
        let mut definition = workflow();
        let one = |key: &str| action(key, json!({}));
        definition["steps"][0]["exit_actions"] = json!([one("leaving")]);
        definition["steps"][1]["actions"] = json!([one("first"), one("second")]);
        definition["steps"][1]["exit_actions"] = json!([one("last")]);
        let definition = validated(definition).unwrap();
        let spot = |place: usize, moment, rank| Spot {
            step: &definition.steps[place],
            moment,
            rank,
        };
        let before = Some(Maker::Before("contact"));
        for (key, at, expected) in [
            ("first", spot(1, Moment::Enter, 1), &before),
            ("second", spot(1, Moment::Enter, 0), &Some(Maker::After)),
            ("first", spot(1, Moment::Enter, 0), &Some(Maker::After)),
            ("first", spot(1, Moment::Exit, 0), &before),
            ("last", spot(1, Moment::Enter, 0), &Some(Maker::After)),
            ("leaving", spot(1, Moment::Enter, 0), &before),
            ("first", spot(2, Moment::Enter, 0), &before),
            ("first", spot(0, Moment::Exit, 0), &Some(Maker::After)),
            ("nothing", spot(2, Moment::Enter, 0), &None),
        ] {
            assert_eq!(definition.maker(key, at), *expected, "{key} {at:?}");
        }
        let events = |at| definition.events_to(at).collect::<Vec<_>>();
        assert_eq!(events(spot(0, Moment::Enter, 0)), ["account.created"]);
        assert_eq!(events(spot(1, Moment::Enter, 0)), [""; 0]);
        assert_eq!(events(spot(1, Moment::Exit, 0)), ["account.updated"]);
        assert_eq!(events(spot(2, Moment::Enter, 0)), ["account.updated"]);
    }
}
