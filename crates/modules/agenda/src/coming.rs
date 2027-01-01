//! What the rules planned, as told to those who look at all that will leave.

use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use crm_guards::Catalogue;
use crm_kernel::culture::Labels;
use crm_kernel::events::{Coming, ModuleTold, Told};
use crm_kernel::uses::Usage;
use crm_kernel::{Result, TenantTx, timezone};
use serde::Serialize;
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use crate::RULE;
use crate::choices;
use crate::rule::{Rule, Side, Unit};
use crate::store::COLUMNS;

/// Why an event leaves then, and what it will do.
#[derive(Serialize, TS)]
#[ts(export, rename = "DateRuleComing")]
struct Details {
    /// The date of the record, and what it is called.
    #[ts(as = "String")]
    day: NaiveDate,
    field: Labels,
    amount: i32,
    unit: Unit,
    side: Side,
    /// Name of the guard that the record must meet then.
    guard: Option<Labels>,
    /// What listens to the event now.
    launches: Vec<Usage>,
}

pub async fn told(tx: &mut TenantTx, planned: &[Coming]) -> Result<Vec<Told>> {
    let ids: HashSet<Uuid> = planned.iter().map(|one| one.rule_id).collect();
    let sql = format!(
        "SELECT {COLUMNS} FROM agenda.rules r
         WHERE id = ANY ($1) AND agenda.is_live(module, object)"
    );
    let rules: Vec<Rule> = sqlx::query_as(AssertSqlSafe(sql))
        .bind(ids.into_iter().collect::<Vec<_>>())
        .fetch_all(tx.conn())
        .await?;
    if rules.is_empty() {
        return Ok(Vec::new());
    }
    let rules: HashMap<Uuid, Rule> = rules.into_iter().map(|rule| (rule.id, rule)).collect();
    let ours = planned
        .iter()
        .filter(|one| rules.contains_key(&one.rule_id));
    let (of, about): (Vec<Uuid>, Vec<Uuid>) = ours.map(|one| (one.rule_id, one.object_id)).unzip();
    let departures: Vec<(Uuid, Uuid, NaiveDate, String)> = sqlx::query_as(
        "SELECT d.rule_id, d.object_id, d.day, d.timezone
         FROM unnest($1::uuid[], $2::uuid[]) asked (rule_id, object_id)
             JOIN agenda.departures d USING (rule_id, object_id)",
    )
    .bind(of)
    .bind(about)
    .fetch_all(tx.conn())
    .await?;
    let departures: HashMap<(Uuid, Uuid), (NaiveDate, String)> = departures
        .into_iter()
        .map(|(rule, record, day, zone)| ((rule, record), (day, zone)))
        .collect();
    let catalogue = Catalogue::load(tx).await?;
    let modules = crm_schemas::module_names(tx).await?;
    let guards = crm_guards::names(tx).await?;
    let events = crm_schemas::business_events(tx).await?.into_iter();
    let events: HashMap<String, Labels> = events.map(|one| (one.key, one.labels)).collect();
    let mut listening: HashMap<&str, Vec<Usage>> = HashMap::new();
    for rule in rules.values() {
        if !listening.contains_key(rule.event.as_str()) {
            let heard_by = crm_schemas::listening_to(tx, &rule.event).await?;
            listening.insert(&rule.event, heard_by);
        }
    }
    let mut told = Vec::new();
    for one in planned {
        let departure = departures.get(&(one.rule_id, one.object_id));
        let (Some(rule), Some((day, zone))) = (rules.get(&one.rule_id), departure) else {
            continue;
        };
        // With the names of today.
        let field = choices::dates(&catalogue, &rule.object).find(|date| date.key == rule.field);
        let details = Details {
            day: *day,
            field: field.map_or_else(|| rule.labels.clone(), |date| date.labels.clone()),
            amount: rule.amount,
            unit: rule.unit,
            side: rule.side,
            guard: (rule.guard.as_ref()).map(|key| guards.get(key).cloned().unwrap_or_default()),
            launches: listening
                .get(rule.event.as_str())
                .cloned()
                .unwrap_or_default(),
        };
        told.push(Told {
            id: one.id,
            labels: events.get(&rule.event).cloned().unwrap_or_default(),
            module: ModuleTold {
                key: rule.module.clone(),
                labels: modules.get(&rule.module).cloned().unwrap_or_default(),
            },
            zone: Some(timezone::named(zone)?),
            setting: RULE,
            setting_id: Some(rule.id),
            details: serde_json::to_value(details)?,
        });
    }
    Ok(told)
}
