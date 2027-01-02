//! What another service gets of the transactions of a service that has the same contract.
//! They write in the same tables: two senders can both have an order `C-1042`, and one
//! would take the place of the other. A step whose key does not tell who sends the message
//! is told, with the way to add it. The scripts are read, never run.
//!
//! The rows of a linked table are looked for among those of their record only: nothing is
//! asked of them.

use std::collections::{BTreeSet, HashMap};

use crm_kernel::culture::{Labels, Language, Names};
use crm_kernel::{Context, Db, Error, Permission, Result, TenantTx, events};
use crm_schemas::{Field, FieldType, Table};
use crm_scripts::{Made, Place};
use crm_webhooks::{Adopting, Copied, Loose, Offering, SENDER, SenderField};
use uuid::Uuid;

use crate::Reason;
use crate::model::{Action, EVENT, Step};
use crate::store::{self, NAME, Transaction};

/// The fields of a message that have its identifier.
const IDENTIFIERS: [&str; 2] = ["_external_id", "_external_id_full"];

/// Of the field that is made for who sends.
const SENDER_KEY: &str = "sender";
const SENDER_NAMES: Names = Names::new("Expéditeur", "Sender", "Remitente", "Absender", "Mittente");

/// An object of a module, with its fields, the archived ones too.
struct Object {
    names: Labels,
    fields: Vec<Field>,
}

impl Object {
    fn label(&self, key: &str) -> Labels {
        let mut fields = self.fields.iter();
        match fields.find(|field| field.key == key) {
            Some(field) => field.labels.clone(),
            None if key == NAME => Names::new("Nom", "Name", "Nombre", "Name", "Nome").into(),
            None => Labels::in_every_language(key),
        }
    }

    /// The field that gets the sender, for a script that gives these names already, and
    /// whether it is to be made.
    fn field_for_sender(&self, given: &BTreeSet<&str>) -> (String, Labels, bool) {
        let numbered = |rank: usize| match rank {
            1 => (SENDER_KEY.to_owned(), Labels::from(SENDER_NAMES)),
            _ => (
                format!("{SENDER_KEY}_{rank}"),
                Labels::in_each(|language| format!("{} {rank}", SENDER_NAMES.get(language))),
            ),
        };
        for rank in 1.. {
            let (key, labels) = numbered(rank);
            if given.contains(key.as_str()) {
                continue;
            }
            let known = self.fields.iter().find(|field| field.key == key);
            match known {
                Some(field) if can_have_sender(field) => return (key, field.labels.clone(), false),
                Some(_) => {}
                None if self
                    .fields
                    .iter()
                    .any(|one| share_name(&one.labels, &labels)) => {}
                None => return (key, labels, true),
            }
        }
        unreachable!("numbers have no end")
    }
}

fn can_have_sender(field: &Field) -> bool {
    field.field_type == FieldType::Text
        && !field.multiple
        && field.norm.is_none()
        && field.archived_at.is_none()
}

fn share_name(one: &Labels, other: &Labels) -> bool {
    Language::ALL.into_iter().any(|language| {
        let name = |labels: &Labels| labels.get(language).map(str::to_lowercase);
        name(one).is_some() && name(one) == name(other)
    })
}

/// What another service can get, with the steps where both would write on the same records.
/// No transaction of the database is open while the scripts are read.
pub async fn offered(
    db: &Db,
    ctx: &Context,
    tables: &'static [Table],
    offering: Offering<'_>,
) -> Result<Vec<Copied>> {
    let mut tx = db.begin(ctx, Permission::Member).await?;
    let every = store::every(&mut tx).await?;
    let is_taken = |method: &String| {
        offering.to.is_some_and(|(service, version)| {
            every.iter().any(|one| {
                one.service_id == service
                    && one.contract_version == version
                    && one.method == *method
            })
        })
    };
    let methods = offering.methods.iter().filter(|name| !is_taken(name));
    let mut all = Vec::new();
    for method in methods {
        let (service, version) = (offering.service, offering.version);
        all.extend(store::of_method(&mut tx, service, version, method).await?);
    }
    if all.is_empty() {
        return Ok(Vec::new());
    }
    let objects = objects(&mut tx, tables).await?;
    let modules = crm_schemas::module_names(&mut tx).await?;
    let tenant = tx.tenant_id();
    drop(tx);
    let mut told = Vec::with_capacity(all.len());
    for one in all {
        let told_apart = offering.told_apart.contains(&one.method);
        let mut loose = Vec::new();
        for (rank, step) in one.steps.iter().enumerate() {
            let Some(object) = objects
                .get(&step.table)
                // Without a key, the company said itself when two of them are the same one.
                .filter(|_| step.action != Action::Add && !step.key.is_empty())
            else {
                continue;
            };
            let made = match db.scripts().reads(tenant, &step.script).await {
                Ok(reads) => reads.made,
                Err(failure) if failure.origin() == crm_scripts::Origin::Crm => {
                    return Err(Error::Unavailable);
                }
                Err(_) => None,
            };
            loose.extend(loose_of(
                rank + 1,
                step,
                made.as_deref(),
                object,
                told_apart,
            ));
        }
        told.push(Copied {
            id: one.id,
            version: one.version,
            module_names: modules
                .get(&one.module)
                .cloned()
                .unwrap_or_else(|| Labels::in_every_language(&one.module)),
            module: one.module,
            method: one.method,
            loose,
        });
    }
    Ok(told)
}

/// Those that a step can write in, by their name in a step.
async fn objects(tx: &mut TenantTx, tables: &'static [Table]) -> Result<HashMap<String, Object>> {
    let mut fields = crm_schemas::fields_by_target(tx).await?;
    let own = crm_schemas::own_objects(tx).await?;
    let linked = crm_schemas::linked_tables(tx, tables).await?;
    let linked: BTreeSet<&str> = linked.into_iter().map(|own| own.table.target).collect();
    let own = own.into_iter().map(|own| &own.table);
    let own = own.filter(|table| !linked.contains(table.target));
    Ok(own
        .map(|table| {
            let object = Object {
                names: table.names.into(),
                fields: fields.remove(table.target).unwrap_or_default(),
            };
            (table.target.to_owned(), object)
        })
        .collect())
}

/// Nothing if the key of this step tells who sends the message, or if its script gives no
/// record. `made`: `None` when nobody can tell what it gives.
fn loose_of(
    step: usize,
    of: &Step,
    made: Option<&[Made]>,
    object: &Object,
    told_apart: bool,
) -> Option<Loose> {
    let tells = |path: &Vec<String>| match &path[..] {
        [event, name] if event == EVENT => {
            name == SENDER || (told_apart && IDENTIFIERS.contains(&name.as_str()))
        }
        _ => false,
    };
    let filled = |made: &Made, key: &str, with: &dyn Fn(&[Vec<String>]) -> bool| {
        let paths = made.fields.get(key).and_then(Option::as_ref);
        paths.is_some_and(|paths| with(paths))
    };
    if let Some(made) = made {
        let tells = |one: &Made| {
            let mut key = of.key.iter();
            key.any(|key| filled(one, key, &|paths| paths.iter().any(tells)))
        };
        if made.iter().all(tells) {
            return None;
        }
    }
    let sender = made.and_then(|made| {
        let only = |paths: &[Vec<String>]| matches!(paths, [path] if path[..] == [EVENT, SENDER]);
        let mut known = made.first()?.fields.keys();
        let known = known.find(|key| made.iter().all(|one| filled(one, key, &only)));
        if let Some(key) = known {
            return Some(SenderField {
                names: object.label(key),
                new: false,
                key: key.clone(),
                script: of.script.clone(),
            });
        }
        if made.iter().any(|one| !one.plain || one.fields.is_empty()) {
            return None;
        }
        let given = made.iter().flat_map(|one| one.fields.keys());
        let given = given.map(String::as_str).collect();
        let (key, names, new) = object.field_for_sender(&given);
        let places: Vec<Place> = made.iter().map(|one| one.at).collect();
        Some(SenderField {
            script: with_sender(&of.script, &places, &key)?,
            names,
            new,
            key,
        })
    });
    Some(Loose {
        step,
        table: object.names.clone(),
        key: of.key.iter().map(|key| object.label(key)).collect(),
        sender,
    })
}

/// The script, with the sender first in each object that it gives. `places`: of their
/// braces.
fn with_sender(script: &str, places: &[Place], key: &str) -> Option<String> {
    let mut at: Vec<usize> = Vec::with_capacity(places.len());
    for place in places {
        let mut lines = script.split_inclusive('\n');
        let before: usize = lines.by_ref().take(place.line - 1).map(str::len).sum();
        let (column, brace) = lines.next()?.char_indices().nth(place.column - 1)?;
        if brace != '{' {
            return None;
        }
        at.push(before + column + 1);
    }
    at.sort_unstable();
    at.dedup();
    let mut script = script.to_owned();
    for at in at.into_iter().rev() {
        let after = &script[at..];
        let space = &after[..after.len() - after.trim_start().len()];
        let told = format!("{space}\"{key}\": $.{EVENT}.{SENDER},");
        let gap = if space.is_empty() { " " } else { "" };
        script.insert_str(at, &format!("{told}{gap}"));
    }
    Some(script)
}

/// Does for a service what was offered.
pub async fn adopt(
    tx: &mut TenantTx,
    tables: &'static [Table],
    all: &[Copied],
    to: Adopting<'_>,
) -> Result<()> {
    let every = store::every(tx).await?;
    let mut made: BTreeSet<(String, String)> = BTreeSet::new();
    for copied in all {
        let before = every.iter().find(|one| one.id == copied.id);
        let same = before.filter(|one| one.version == copied.version);
        let Some(before) = same else {
            let last = events::history(tx, copied.id, None, 1).await?;
            let by = last.into_iter().next().and_then(|event| event.actor_name);
            return Err(Error::conflict(Reason::TransactionChanged { by }));
        };
        store::check_method(tx, to.service, to.version, &before.method).await?;
        store::check_free(tx, to.service, to.version, &before.method).await?;
        let mut steps = before.steps.clone();
        for loose in copied.loose.iter().filter(|_| to.with_sender) {
            let Some(sender) = &loose.sender else {
                continue;
            };
            let Some(step) = steps.get_mut(loose.step - 1) else {
                continue;
            };
            if sender.new && made.insert((step.table.clone(), sender.key.clone())) {
                let labels = sender.names.clone();
                crm_schemas::add_text(tx, tables, &step.table, &sender.key, labels).await?;
            }
            step.key.push(sender.key.clone());
            step.script.clone_from(&sender.script);
        }
        let mut steps = store::checked(tx, tables, &before.module, steps).await?;
        let looked_at = to.other_contract;
        steps.iter_mut().for_each(|step| step.copied = looked_at);
        let new = Transaction {
            id: Uuid::now_v7(),
            service_id: to.service,
            contract_version: to.version.to_owned(),
            version: 1,
            steps,
            copied_from: to.other_contract.then(|| before.method.clone()),
            ..before.clone()
        };
        store::insert(tx, &new).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::model::Missing;

    use super::*;

    fn field(key: &str, field_type: FieldType, labels: Labels) -> Field {
        serde_json::from_value(serde_json::json!({
            "id": Uuid::nil(), "schema_id": Uuid::nil(), "key": key, "labels": labels,
            "type": field_type, "multiple": false, "required": false, "position": 0,
            "personal": false, "created_at": "2026-01-01T00:00:00Z",
        }))
        .unwrap()
    }

    fn orders(fields: Vec<Field>) -> Object {
        Object {
            names: Labels::in_every_language("Commandes"),
            fields,
        }
    }

    /// `{` at each of these places, with what each name reads.
    fn made(at: (usize, usize), plain: bool, fields: &[(&str, &[&str])]) -> Made {
        let path = |path: &&str| path.split('.').map(str::to_owned).collect();
        let fields = fields
            .iter()
            .map(|(name, paths)| ((*name).to_owned(), Some(paths.iter().map(path).collect())));
        Made {
            at: Place {
                line: at.0,
                column: at.1,
            },
            plain,
            fields: fields.collect(),
        }
    }

    fn step(script: &str, key: &[&str]) -> Step {
        Step {
            table: "m_sales.order".to_owned(),
            action: Action::Upsert,
            key: key.iter().map(|key| (*key).to_owned()).collect(),
            script: script.to_owned(),
            missing: Missing::Keep,
            copied: false,
        }
    }

    const SCRIPT: &str = r#"{ "name": $.event.number, "shop": $.event._sender }"#;
    const NUMBER: (&str, &[&str]) = ("name", &["event.number"]);
    const SHOP: (&str, &[&str]) = ("shop", &["event._sender"]);

    #[test]
    fn a_key_that_tells_who_sends_is_left_as_it_is() {
        let told = |key: &[&str], fields: &[(&str, &[&str])], told_apart| {
            let made = [made((1, 1), true, fields)];
            let step = step(SCRIPT, key);
            loose_of(1, &step, Some(&made), &orders(Vec::new()), told_apart).is_none()
        };
        assert!(told(&["name", "shop"], &[NUMBER, SHOP], false));
        assert!(!told(&["name"], &[NUMBER, SHOP], false));
        // Together with something else.
        let both: (&str, &[&str]) = ("name", &["event._sender", "event.number"]);
        assert!(told(&["name"], &[both], false));
        // Its identifier does, if the sender is in there.
        let identifier: (&str, &[&str]) = ("name", &["event._external_id"]);
        assert!(told(&["name"], &[identifier], true));
        assert!(!told(&["name"], &[identifier], false));
        // Something that the other program wrote is not the field of the CRM.
        assert!(!told(
            &["name"],
            &[("name", &["event.client._sender"])],
            false
        ));
        // A script that gives nothing, and one that nobody can follow.
        let object = orders(Vec::new());
        let step = step(SCRIPT, &["name"]);
        assert!(loose_of(1, &step, Some(&[]), &object, false).is_none());
        let lost = loose_of(1, &step, None, &object, false).unwrap();
        assert!(lost.sender.is_none());
    }

    #[test]
    fn the_sender_goes_in_a_field_that_has_it_or_in_a_new_one() {
        let sender = |fields: &[(&str, &[&str])], object: &Object| {
            let made = [made((1, 1), true, fields)];
            let step = step(SCRIPT, &["name"]);
            let loose = loose_of(2, &step, Some(&made), object, false).unwrap();
            assert_eq!(loose.step, 2);
            let sender = loose.sender.unwrap();
            (sender.key, sender.new, sender.script != SCRIPT)
        };
        let new = |key: &str| (key.to_owned(), true, true);
        let none = orders(Vec::new());
        assert_eq!(
            sender(&[NUMBER, SHOP], &none),
            ("shop".to_owned(), false, false)
        );
        assert_eq!(sender(&[NUMBER], &none), new("sender"));
        let named = |field_type| field("sender", field_type, Labels::from(SENDER_NAMES));
        let text = orders(vec![named(FieldType::Text)]);
        assert_eq!(sender(&[NUMBER], &text), ("sender".to_owned(), false, true));
        // It has something else already, or cannot have it.
        let given: (&str, &[&str]) = ("sender", &["event.shop"]);
        assert_eq!(sender(&[NUMBER, given], &text), new("sender_2"));
        let number = orders(vec![named(FieldType::Number)]);
        assert_eq!(sender(&[NUMBER], &number), new("sender_2"));
        let other = field("who", FieldType::Text, Labels::from(SENDER_NAMES));
        assert_eq!(sender(&[NUMBER], &orders(vec![other])), new("sender_2"));
        // `$` is something else inside.
        let inside = [made((1, 1), false, &[NUMBER])];
        let step = step(SCRIPT, &["name"]);
        let loose = loose_of(1, &step, Some(&inside), &none, false).unwrap();
        assert!(loose.sender.is_none());
    }

    #[test]
    fn a_script_gets_the_sender_where_it_gives_a_record() {
        let with = |script: &str, places: &[(usize, usize)]| {
            let places = places.iter().map(|(line, column)| Place {
                line: *line,
                column: *column,
            });
            let places: Vec<Place> = places.collect();
            with_sender(script, &places, "sender")
        };
        assert_eq!(
            with(r#"{ "a": 1 }"#, &[(1, 1)]).unwrap(),
            r#"{ "sender": $.event._sender, "a": 1 }"#
        );
        assert_eq!(
            with(r#"{"a": 1}"#, &[(1, 1)]).unwrap(),
            r#"{"sender": $.event._sender, "a": 1}"#
        );
        assert_eq!(
            with("{\n  \"a\": 1\n}", &[(1, 1)]).unwrap(),
            "{\n  \"sender\": $.event._sender,\n  \"a\": 1\n}"
        );
        assert_eq!(
            with(
                "[ { \"é\": 1 }, { \"b\": 2 },\n{ \"c\": 3 } ]",
                &[(1, 3), (1, 15), (2, 1)]
            )
            .unwrap(),
            "[ { \"sender\": $.event._sender, \"é\": 1 }, { \"sender\": $.event._sender, \"b\": 2 },\n{ \"sender\": $.event._sender, \"c\": 3 } ]"
        );
        assert_eq!(with("$.a", &[(1, 1)]), None);
    }
}
