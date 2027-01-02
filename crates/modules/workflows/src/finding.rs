//! An action that uses the record that is there already, before it makes another one. The
//! duplicate rules of the company tell which one it is.
//!
//! The record is always made first, then undone if it is there already: the rules compare what
//! is really saved, and two workflows that make the same one at the same time wait for each
//! other.
//!
//! - The same one, for an exact rule: it is used, without asking anyone.
//! - One that only looks like it, or that is archived: someone who presses a button chooses,
//!   among those that they see. Without anyone, a new one is made, and it says which ones it
//!   looks like.
//!
//! Two rules that find two records find none: the action fails, and nothing is written. The rules
//! of the tables linked to the record count too: a contact is found by its e-mail.
//!
//! Only the empty fields of a record that is found are filled in, and its rows only get what
//! they lack: see [`crm_transactions::add_rows`]. A link to several records has one more. What
//! only some records have stays as it is.

use std::collections::BTreeMap;

use crm_kernel::culture::Labels;
use crm_kernel::fields::Kind;
use crm_kernel::records::{self, RecordType};
use crm_kernel::{Context, Error, Result, TenantTx};
use crm_schemas::{Candidate, is_empty, property_key, record_values, specialization_key};
use crm_services::{Call, Field, Inputs};
use crm_transactions::{apart, row_field};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;
use uuid::Uuid;

use crate::Reason;
use crate::acting::{Going, Made};
use crate::model::Action;

/// What someone chose for a record that an action is about to make.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "RecordSettled")]
pub enum Settled {
    /// Another one, even if it looks like others.
    Create,
    /// This one. It is restored first if it is archived.
    Use(Uuid),
}

/// Someone is there to choose.
pub struct Settling {
    /// Who: only what they see is told.
    ctx: Context,
    /// Nothing is done as long as something is left for them to choose.
    ask: bool,
    /// None if they saw nothing yet.
    settled: Option<BTreeMap<String, Settled>>,
}

/// What becomes of a record, as the person who can choose is told.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, rename = "RecordToSettle")]
pub struct ToSettle {
    /// Key of the action.
    pub action: String,
    /// Of the type of the record.
    pub object: Labels,
    /// What it is called, or would be. None if the person does not see it.
    pub name: Option<String>,
    /// Always a new one, whatever is there.
    pub always_new: bool,
    /// It is the same one as a record that is there: it will be used. With the names of the
    /// fields that say so.
    pub same: Option<Vec<Labels>>,
    /// Those that it may be. The person chooses one of them, or a new one.
    pub candidates: Vec<Candidate>,
}

impl Settling {
    pub fn new(ctx: Context, ask: bool, settled: Option<BTreeMap<String, Settled>>) -> Self {
        Self { ctx, ask, settled }
    }

    fn of(&self, action: &str) -> Option<Settled> {
        self.settled.as_ref()?.get(action).copied()
    }

    /// Refuses to go on while the person has something to see or to choose.
    pub fn check(&self, records: Vec<ToSettle>) -> Result<()> {
        let settled = self.settled.as_ref();
        match records.iter().any(|one| is_left(self.ask, settled, one)) {
            true => Err(Error::conflict(Reason::RecordsToSettle { records })),
            false => Ok(()),
        }
    }

    /// What the person sees of a record that was just made: its name, and those that it may be.
    async fn seen(
        &self,
        tx: &mut TenantTx,
        kind: &RecordType,
        id: Uuid,
    ) -> Result<(Option<String>, Vec<Candidate>)> {
        let system = tx.asked_by(self.ctx.clone());
        let seen = async {
            let name = crm_schemas::record_names(tx, kind, &[id])
                .await?
                .remove(&id);
            let all = crm_schemas::candidates_of(tx, kind.object.name, id).await?;
            Ok((name, all))
        };
        let seen = seen.await;
        tx.asked_by(system);
        seen
    }
}

/// Whether the person has still something to see of a record, or to choose.
fn is_left(ask: bool, settled: Option<&BTreeMap<String, Settled>>, one: &ToSettle) -> bool {
    match settled.and_then(|all| all.get(&one.action)) {
        Some(Settled::Create) => false,
        // The one that they chose is no longer one of them.
        Some(Settled::Use(_)) => !one.always_new && one.same.is_none(),
        None if !ask => false,
        None if settled.is_none() => !one.always_new,
        None => !one.candidates.is_empty(),
    }
}

/// The record that is the same one as what was refused, with the names of the fields.
fn same_in(error: &Error) -> Option<(Uuid, Vec<Labels>)> {
    let reason = error.reason()?;
    if reason.get("reason")? != "duplicate" {
        return None;
    }
    let id = reason.get("record")?.get("id")?.as_str()?.parse().ok()?;
    let fields = reason.get("fields").cloned().unwrap_or_default();
    Some((id, serde_json::from_value(fields).unwrap_or_default()))
}

async fn point(tx: &mut TenantTx, sql: &'static str) -> Result<()> {
    sqlx::query(sql).execute(tx.conn()).await?;
    Ok(())
}

impl Going<'_> {
    /// Makes the record that an action adds, unless it has to find it first. With what whoever
    /// can choose is told.
    pub async fn record(
        &self,
        tx: &mut TenantTx,
        action: &Action,
        kind: &RecordType,
        (fields, values): (&[Field], &Inputs),
        call: Call,
    ) -> Result<(Made, Option<ToSettle>)> {
        let told = |name, same, candidates| ToSettle {
            action: action.key.clone(),
            object: kind.object.names.into(),
            name,
            always_new: !action.find_first,
            same,
            candidates,
        };
        point(tx, "SAVEPOINT finding").await?;
        let done = call.run(tx).await;
        let id = match done {
            Ok(found) => {
                let id = found.first().and_then(|one| one.get("record"));
                let id = id.and_then(|id| id.parse().ok());
                id.ok_or_else(|| Error::Internal("a record without an id".to_owned()))?
            }
            Err(error) => {
                let same = same_in(&error).filter(|_| action.find_first);
                let (id, same) = same.ok_or(error)?;
                // Two rules that are not about the same one: nobody knows which one it is.
                let (own, rows) = apart(values);
                let known = crm_transactions::known(tx, kind, &own, &rows).await?;
                if known.iter().any(|one| *one != id) {
                    return Err(Error::conflict(Reason::SeveralRecords));
                }
                point(tx, "RELEASE SAVEPOINT finding").await?;
                let told = match self.settling.filter(|one| one.ask) {
                    Some(settling) => {
                        let (name, _) = settling.seen(tx, kind, id).await?;
                        Some(told(name, Some(same), Vec::new()))
                    }
                    None => None,
                };
                let made = self.found(tx, kind, id, (fields, values)).await?;
                return Ok((made, told));
            }
        };
        let choice = self.settling.and_then(|one| one.of(&action.key));
        let mut seen = None;
        if let Some(settling) = self.settling.filter(|one| one.ask || choice.is_some()) {
            let (name, mut candidates) = settling.seen(tx, kind, id).await?;
            if !action.find_first {
                candidates.clear();
            }
            if let Some(Settled::Use(chosen)) = choice
                && let Some(one) = candidates.iter().find(|one| one.id == chosen)
            {
                point(tx, "ROLLBACK TO SAVEPOINT finding").await?;
                point(tx, "RELEASE SAVEPOINT finding").await?;
                if one.archived {
                    records::set_archived(tx, kind.object.name, chosen, false).await?;
                }
                let made = self.found(tx, kind, chosen, (fields, values)).await?;
                let told = told(Some(one.name.clone()), Some(one.fields.clone()), Vec::new());
                return Ok((made, Some(told)));
            }
            seen = Some(told(name, None, candidates));
        }
        point(tx, "RELEASE SAVEPOINT finding").await?;
        Ok((Made::added(tx, kind, id).await?, seen))
    }

    /// Fills in what is empty in a record that is there already.
    async fn found(
        &self,
        tx: &mut TenantTx,
        kind: &RecordType,
        id: Uuid,
        (fields, values): (&[Field], &Inputs),
    ) -> Result<Made> {
        let object = kind.object.name;
        let row = self.read(tx, object, id).await?.ok_or(Error::NotFound)?;
        let (mut filled, mut changed) = (Vec::new(), Map::new());
        for field in fields {
            let Some(value) = values.get(&field.key) else {
                continue;
            };
            // What some records only have cannot be told from here, and its rows come after.
            let is_own =
                specialization_key(&field.key).is_none() && row_field(&field.key).is_none();
            if is_empty(value) || !is_own {
                continue;
            }
            let now = row.value(&field.key);
            let value = match now.filter(|now| !is_empty(now)) {
                None => value.clone(),
                Some(now) => match more(field, now, value) {
                    Some(all) => all,
                    None => continue,
                },
            };
            changed.insert(field.key.clone(), value);
            filled.push(field.labels.clone());
        }
        if !changed.is_empty() {
            let those = fields
                .iter()
                .filter(|field| changed.contains_key(&field.key));
            let those: Vec<Field> = those.cloned().collect();
            let norms = crm_schemas::norms(tx, &crm_schemas::norms_of(&those)).await?;
            let changed = crm_services::check(&those, &norms, &changed)?;
            let done = records::change(tx, object, id, &record_values(&changed)).await;
            done.map_err(|error| error.within("inputs"))?;
        }
        let (_, rows) = apart(values);
        let added = crm_transactions::add_rows(tx, kind, id, &rows).await;
        let added = added.map_err(|error| error.within("inputs"))?;
        filled.extend(fields.iter().filter_map(|field| {
            let (table, key) = row_field(&field.key)?;
            let key = format!("{table}.{}", property_key(key).unwrap_or(key));
            added.contains(&key).then(|| field.labels.clone())
        }));
        Ok(Made {
            found: true,
            filled,
            ..Made::new(kind, id)
        })
    }
}

/// What a link to several records leads to with these ones besides. None if it has them all,
/// or for another field.
fn more(field: &Field, now: &Value, value: &Value) -> Option<Value> {
    if !field.multiple || field.kind != Kind::Record {
        return None;
    }
    let (Value::Array(now), Value::Array(others)) = (now, value) else {
        return None;
    };
    let mut all = now.clone();
    all.extend(others.iter().filter(|one| !now.contains(one)).cloned());
    (all.len() > now.len()).then_some(Value::Array(all))
}

#[cfg(test)]
mod tests {
    use crm_kernel::culture::Names;
    use serde_json::json;

    use super::*;

    const NAMES: Names = Names::new("a", "a", "a", "a", "a");

    #[test]
    fn a_link_to_several_records_only_gets_what_it_lacks() {
        let several = Field {
            multiple: true,
            ..Field::new("extended.leads", NAMES, Kind::Record)
        };
        let both = Some(json!(["a", "b"]));
        assert_eq!(more(&several, &json!(["a"]), &json!(["a", "b"])), both);
        assert_eq!(more(&several, &json!(["a", "b"]), &json!(["b"])), None);
        let texts = Field {
            multiple: true,
            ..Field::new("extended.names", NAMES, Kind::Text)
        };
        assert_eq!(more(&texts, &json!(["a"]), &json!(["b"])), None);
    }

    #[test]
    fn the_person_sees_before_they_choose() {
        let one = |always_new, candidates: usize| ToSettle {
            action: "a".to_owned(),
            object: NAMES.into(),
            name: None,
            always_new,
            same: None,
            candidates: vec![
                Candidate {
                    id: Uuid::nil(),
                    name: "A".to_owned(),
                    archived: false,
                    same: false,
                    fields: Vec::new(),
                };
                candidates
            ],
        };
        let chosen = |how| BTreeMap::from([("a".to_owned(), how)]);
        // Nothing was looked for.
        assert!(!is_left(true, None, &one(true, 0)));
        assert!(is_left(true, None, &one(false, 0)));
        assert!(!is_left(false, None, &one(false, 1)));
        // The one that they chose is gone: nothing else is done in its place.
        let gone = chosen(Settled::Use(Uuid::nil()));
        assert!(is_left(false, Some(&gone), &one(false, 0)));
        // They saw it: only what the CRM cannot tell is left.
        let none = BTreeMap::new();
        assert!(!is_left(true, Some(&none), &one(false, 0)));
        assert!(is_left(true, Some(&none), &one(false, 1)));
        let new = chosen(Settled::Create);
        assert!(!is_left(true, Some(&new), &one(false, 1)));
    }
}
