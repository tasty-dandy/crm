//! What a module knows of the records of any type without being one of their fields: at
//! which step of a workflow they are, and for how long, or what is said of the zone where
//! their address is. It is worked out when it is read, in a single place: lists, conditions,
//! widgets and reports all take it from here.

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::Value;

use crate::culture::{Labels, Names};
use crate::uses::Setting;
use crate::{Result, TenantTx};

/// Before the key of those of a workflow: no field has it, since those of the tenant come
/// after « extended. » and those of the program have no dot.
pub const PREFIX: &str = "workflow.";
/// The same for those of a zone: then the keys of the set and of the property.
pub const ZONE: &str = "zone.";

/// What they end with, after the keys of the module and of the workflow.
pub const STEP: &str = "step";
pub const SINCE: &str = "since";
pub const LATE: &str = "late";
/// Before the key of a step.
pub const TIME: &str = "time.";

/// Kinds of settings that they come from: a workflow, in its module, and a step of it, in
/// « module.workflow ».
pub const OF_WORKFLOW: &str = "workflow";
pub const OF_STEP: &str = "workflow.step";
/// A set of zones, and a property of its zones, in the key of the set.
pub const OF_ZONES: &str = "zone_set";
pub const OF_ZONE: &str = "zone_set.property";

/// Whether a kind of setting gives some: [`relies_on`] tells which ones.
pub fn come_from(kind: &str) -> bool {
    matches!(kind, OF_WORKFLOW | OF_STEP | OF_ZONES | OF_ZONE)
}

/// The rows that those of a workflow are worked out from, and the column there that has the id
/// of the record: see [`Measure::reads`].
pub const TABLE: &str = "workflows.instances";
pub const RECORD: &str = "record_id";

/// What a [`Kind::Duration`] is a number of, where only the number is shown.
pub const DAYS: Names = Names::new("jours", "days", "días", "Tage", "giorni");

/// What stands for the id of the record in [`Measure::sql`].
const ID: &str = "#id";

#[derive(Clone, Debug)]
pub enum Kind {
    /// One of these, by its key.
    Step(Arc<[(String, Labels)]>),
    /// A number of days, that may have a part of one.
    Duration,
    /// Yes or no, never missing.
    Flag,
    Text,
    Number,
}

#[derive(Clone, Debug)]
pub struct Measure {
    /// Starts with [`PREFIX`] or with [`ZONE`]. Among those of a type of record. Never changes: settings
    /// have it.
    pub key: String,
    pub labels: Labels,
    pub kind: Kind,
    /// What gives it, where `#id` is the id of the record. NULL if there is none.
    pub sql: Arc<str>,
    /// The rows that it is worked out from, and the column there that has the id of the record:
    /// what is kept of a measure changes with them, and with the day.
    pub reads: (&'static str, &'static str),
}

impl Measure {
    pub fn is_one(key: &str) -> bool {
        key.starts_with(PREFIX) || key.starts_with(ZONE)
    }
}

/// The value for the record with this id, both in SQL.
pub fn of(sql: &str, id: &str) -> String {
    sql.replace(ID, id)
}

/// Those of each type of record that has some, as the modules tell them.
pub async fn all(tx: &mut TenantTx) -> Result<HashMap<String, Vec<Measure>>> {
    let settings = tx.settings();
    let mut all: HashMap<String, Vec<Measure>> = HashMap::new();
    for module in settings.modules() {
        for (object, measures) in module.measures(tx).await? {
            all.entry(object).or_default().extend(measures);
        }
    }
    Ok(all)
}

/// The measure of the same workflow that ends with this.
pub fn beside(step: &str, end: &str) -> Option<String> {
    let base = step.strip_suffix(STEP)?;
    let base = base.starts_with(PREFIX).then_some(base)?;
    Some(format!("{base}{end}"))
}

/// Whether a setting that has this measure relies on a workflow, on one of its steps, or on a
/// set of zones.
/// `value`: what it compares the measure with, if it does.
pub fn relies_on(key: &str, value: Option<&Value>, setting: &Setting<'_>) -> bool {
    let (within, name) = (setting.within, setting.key);
    let of = |base: &str| {
        let rest = key.strip_prefix(PREFIX)?.strip_prefix(base)?;
        rest.strip_prefix('.').map(str::to_owned)
    };
    match setting.kind {
        OF_WORKFLOW => of(&format!("{within}.{name}")).is_some(),
        OF_STEP => of(within).is_some_and(|rest| {
            let names = |value: &Value| value.as_str() == Some(name);
            let compared = value.is_some_and(|value| match value {
                Value::Array(values) => values.iter().any(names),
                one => names(one),
            });
            rest.strip_prefix(TIME) == Some(name) || (rest == STEP && compared)
        }),
        OF_ZONES => key
            .strip_prefix(ZONE)
            .and_then(|rest| rest.split_once('.'))
            .is_some_and(|(set, _)| set == name),
        OF_ZONE => key
            .strip_prefix(ZONE)
            .and_then(|rest| rest.split_once('.'))
            .is_some_and(|(set, property)| set == within && property == name),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_setting_relies_on_the_workflow_and_on_the_steps_that_it_names() {
        let on = |kind, within, key| Setting { kind, within, key };
        let workflow = on(OF_WORKFLOW, "support", "main");
        assert!(relies_on("workflow.support.main.since", None, &workflow));
        assert!(!relies_on("workflow.support.mainly.since", None, &workflow));
        assert!(!relies_on("extended.main", None, &workflow));
        let step = on(OF_STEP, "support.main", "open");
        assert!(relies_on("workflow.support.main.time.open", None, &step));
        assert!(!relies_on("workflow.support.main.time.opened", None, &step));
        assert!(!relies_on("workflow.support.main.since", None, &step));
        let key = "workflow.support.main.step";
        assert!(relies_on(key, Some(&json!("open")), &step));
        assert!(relies_on(key, Some(&json!(["new", "open"])), &step));
        assert!(!relies_on(key, Some(&json!("new")), &step));
        assert!(!relies_on(key, None, &step));
    }

    #[test]
    fn a_setting_relies_on_the_zones_that_it_names() {
        let on = |kind, within, key| Setting { kind, within, key };
        let key = "zone.postal.code";
        assert!(relies_on(key, None, &on(OF_ZONES, "", "postal")));
        assert!(!relies_on(key, None, &on(OF_ZONES, "", "post")));
        assert!(relies_on(key, None, &on(OF_ZONE, "postal", "code")));
        assert!(!relies_on(key, None, &on(OF_ZONE, "postal", "name")));
        assert!(!relies_on(key, None, &on(OF_WORKFLOW, "postal", "code")));
    }

    #[test]
    fn the_measures_of_a_workflow_are_together() {
        let beside = |key: &str| beside(key, SINCE);
        let since = beside("workflow.support.main.step");
        assert_eq!(since.as_deref(), Some("workflow.support.main.since"));
        assert_eq!(beside("extended.step"), None);
    }
}
