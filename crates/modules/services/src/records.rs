//! What the scripts of a module can read of the records of the CRM, with the function
//! `record("account", $.account)`: one record at a time, by its id, and only if whoever
//! the script runs for sees it.

use std::collections::HashSet;
use std::pin::Pin;

use crm_kernel::culture::Labels;
use crm_kernel::records::RecordType;
use crm_kernel::{Context, Db, Error, Permission, Result, TenantTx};
use crm_schemas::block_of;
use crm_scripts::{Records, Unread, Wanted};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::Reason;

/// Reads for the scripts of a module, and for someone. No transaction is open while a
/// script computes: each record has its own.
pub struct Reading<'a> {
    pub db: &'a Db,
    pub ctx: &'a Context,
    /// Key of the module.
    pub module: &'a str,
    pub giving: Giving<'a>,
}

/// Which masked values a script has in full: see [`crm_kernel::masks`].
#[derive(Clone, Copy)]
pub enum Giving<'a> {
    /// None: nothing leaves, or someone looks at what does.
    Masked,
    /// Those that it names, for a service that is really called. The history of the record
    /// says that this one got them, before the script does.
    Whole {
        service: &'a Labels,
        script: &'a str,
    },
}

impl<'a> Giving<'a> {
    /// The name of the service, if this field is for it.
    fn to(self, key: &str) -> Option<&'a Labels> {
        match self {
            Self::Whole { service, script } if names(script, key) => Some(service),
            _ => None,
        }
    }
}

/// Whether a script has this word. One that takes a whole record, without naming any of its
/// fields, has the masks.
fn names(script: &str, key: &str) -> bool {
    let words = script.split(|one: char| !one.is_ascii_alphanumeric() && one != '_');
    words.into_iter().any(|word| word == key)
}

impl Records for Reading<'_> {
    fn read<'a>(
        &'a self,
        wanted: &'a Wanted,
    ) -> Pin<Box<dyn Future<Output = std::result::Result<Option<String>, Unread>> + Send + 'a>>
    {
        Box::pin(async move {
            let found = self.one(wanted).await.map_err(|error| {
                tracing::error!(?error, object = wanted.object, "a script could not read");
                Unread
            })?;
            Ok(found.map(|found| Value::Object(found).to_string()))
        })
    }
}

impl Reading<'_> {
    /// Nothing says why there is none.
    async fn one(&self, wanted: &Wanted) -> Result<Option<Map<String, Value>>> {
        let Ok(id) = Uuid::parse_str(&wanted.key) else {
            return Ok(None);
        };
        let mut tx = self.db.begin(self.ctx, Permission::Member).await?;
        let needs = crm_schemas::needs_of(&mut tx, self.module).await?;
        if !is_near(self.module, &needs, &wanted.object) {
            return Ok(None);
        }
        let records = tx.records().await?;
        let record = (records.iter()).find(|record| record.object.name == wanted.object);
        match record {
            Some(record) => {
                let found = read(&mut tx, self.ctx, record, id, self.giving).await?;
                tx.commit().await?;
                Ok(found)
            }
            None => Ok(None),
        }
    }
}

/// Whether a module can read these records: its own, and those of the modules that it says
/// it needs, that of the program included.
pub fn is_near(module: &str, needs: &[String], object: &str) -> bool {
    let of = block_of(object);
    of == module || needs.iter().any(|key| key == of)
}

/// A record as a script has it: its id, its fields and its properties, all at the top. A
/// property never hides a field of the same name. `None` if there is no such record, if it
/// is archived, or if this person does not see it. Commit before giving it: that is when the
/// history says who has the masked values.
pub async fn read(
    tx: &mut TenantTx,
    ctx: &Context,
    record: &RecordType,
    id: Uuid,
    giving: Giving<'_>,
) -> Result<Option<Map<String, Value>>> {
    let Some(row) = crm_presets::row(tx, ctx, record, id).await? else {
        return Ok(None);
    };
    let whole: Vec<_> = (row.all_whole())
        .filter_map(|(field, value)| Some((giving.to(&field.key)?, field.clone(), value.clone())))
        .collect();
    let Value::Object(columns) = row.columns else {
        return Ok(None);
    };
    if columns.get("archived_at").is_some_and(|at| !at.is_null()) {
        return Ok(None);
    }
    let told = |key: &String| {
        // Anything else, a secret for instance, is never given.
        *key == "id" || record.object.fields.iter().any(|one| one.key == key)
    };
    let mut all = row.extended;
    for (service, field, value) in whole {
        crm_schemas::note_shown(tx, record.object.name, id, &field, Some(service)).await?;
        all.insert(field.key, value);
    }
    all.extend(columns.into_iter().filter(|(key, _)| told(key)));
    Ok(Some(all))
}

/// The names that a script finds in a record of this type. `None` if there is no such type.
pub async fn keys(tx: &mut TenantTx, object: &str) -> Result<Option<HashSet<String>>> {
    let records = tx.records().await?;
    let Some(record) = records.iter().find(|record| record.object.name == object) else {
        return Ok(None);
    };
    let mut keys: HashSet<String> = (record.object.fields.iter())
        .map(|field| field.key.to_owned())
        .collect();
    keys.insert("id".to_owned());
    let definition = crm_schemas::definition_of(tx, record).await?;
    let properties = definition.iter().flat_map(|all| all.active_fields());
    keys.extend(properties.map(|field| field.key.clone()));
    Ok(Some(keys))
}

/// Refuses types of record that are not there, or that the module does not say it needs.
pub async fn check(tx: &mut TenantTx, module: &str, objects: &[String]) -> Result<()> {
    if objects.is_empty() {
        return Ok(());
    }
    let needs = crm_schemas::needs_of(tx, module).await?;
    let records = tx.records().await?;
    for object in objects {
        if !records.iter().any(|record| record.object.name == object) {
            let object = object.clone();
            return Err(Error::invalid(Reason::ScriptObjectUnknown { object }));
        }
        if !is_near(module, &needs, object) {
            return Err(Error::invalid(Reason::ScriptObjectOutOfReach {
                object: object.clone(),
                module: block_of(object).to_owned(),
            }));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_has_in_full_what_it_names() {
        for (script, named) in [
            ("{ iban: $.iban }", true),
            (r#"{ "account": record("account", $.account).iban }"#, true),
            ("$", false),
            ("{ a: $.iban_name, b: $.my_iban }", false),
        ] {
            assert_eq!(names(script, "iban"), named, "{script}");
        }
    }

    #[test]
    fn a_script_reads_its_module_and_those_it_needs() {
        let needs = ["base".to_owned(), "support".to_owned()];
        for (object, near) in [
            ("account", true),
            ("m_postal:letter", true),
            ("m_support:ticket", true),
            ("m_stock:item", false),
        ] {
            assert_eq!(is_near("postal", &needs, object), near, "{object}");
        }
        assert!(!is_near("postal", &[], "account"));
    }
}
