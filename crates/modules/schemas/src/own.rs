//! The objects that each tenant makes in its modules, told to the rest of the
//! program in the same words as those of the modules of the program.
//!
//! The names of a schema and of a table come from here and nowhere else:
//! [`Object::table`] gives none for a key that is not one, whatever the settings
//! that it is read from. What is made with them goes in SQL statements as it is.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};

use crm_kernel::culture::{self, Labels, Language, Names};
use crm_kernel::events::names::{ARCHIVED, CREATED, MERGED, RESTORED, UPDATED};
use crm_kernel::events::{Column, EventType, ObjectType};
use crm_kernel::screens::{Screen, Supplied};
use crm_kernel::structure::{ObjectTable, Shown};
use crm_kernel::views::Shows;
use crm_kernel::{
    Assignment, CopiedTable, Error, IN_CHARGE, Mask, OWN_PREFIX, OwnObject, Permission, Result,
    SettingsState, TenantTx, quoted,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use ts_rs::TS;
use uuid::Uuid;

use crate::model::is_key;
use crate::reference::REFERENCE;
use crate::{FieldType, Table, linked, store};

/// Full name of the table.
pub const OBJECTS: &str = "schemas.objects";

/// Of a key, for the names made from it: see `kernel.track_table`.
pub const MAX_LENGTH: usize = 40;

/// Start of the names of what the properties make in the same schema.
const PROPERTIES: &str = "x_";

/// Ends of the names of what goes with a table in its schema.
const ENDS: [&str; 5] = ["_history", "_inner", "_open", "_pkey", "_idx"];

const NAME: Column = Column {
    key: "name",
    names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
};

const ANONYMISED: Names = Names::new(
    "Anonymisation",
    "Anonymised",
    "Anonimización",
    "Anonymisierung",
    "Anonimizzazione",
);
const KEPT: Names = Names::new(
    "Conservation prolongée",
    "Kept for longer",
    "Conservación prolongada",
    "Länger aufbewahrt",
    "Conservazione prolungata",
);

/// What every object has, as an account does.
const COLUMNS: &[Column] = &[NAME, IN_CHARGE];

const SHOWN: &[Shown] = &[
    Shown::text(NAME.key).required().asked(),
    Shown::link(IN_CHARGE.key).asked(),
];

/// An object that the tenant made.
#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow, TS)]
#[ts(export, rename = "OwnObject")]
pub struct Object {
    pub id: Uuid,
    /// Key of its module.
    pub module: String,
    pub key: String,
    /// One of them, then several.
    #[sqlx(json)]
    pub labels: Labels,
    #[sqlx(json)]
    pub plurals: Labels,
    /// How long its records are kept after the last time that counts. None: for ever.
    #[serde(default)]
    pub retention_years: Option<i32>,
    /// `extended.` then the key of the date that it is counted from. None: their last activity.
    #[serde(default)]
    pub retention_from: Option<String>,
}

/// An object of a tenant, for the kernel and for this module.
#[derive(Debug)]
pub struct Own {
    pub object: OwnObject,
    pub table: Table,
}

/// Whether an object could not have this key: something else in its schema has
/// this name, or could.
pub fn is_reserved(key: &str) -> bool {
    key.starts_with(PROPERTIES) || ENDS.iter().any(|end| key.ends_with(end))
}

pub fn is_name(key: &str, max: usize) -> bool {
    is_key(key) && key.len() <= max && key.starts_with(|c: char| c.is_ascii_lowercase())
}

/// Key of the module of the tenant that this object is in, or the one with this
/// table. Nothing for those of the program.
pub fn module_of(target: &str) -> Option<&str> {
    let (schema, _) = target.split_once(['.', ':'])?;
    schema.strip_prefix(OWN_PREFIX)
}

/// Whether this could be the name of a type of record, of the program or of a
/// tenant.
pub fn is_object(name: &str) -> bool {
    let key = name
        .strip_prefix(OWN_PREFIX)
        .and_then(|own| own.split_once(':'));
    match key {
        Some((module, key)) => is_key(module) && is_key(key),
        None => is_key(name),
    }
}

/// For a table of settings about types of record: the ids of the rows about an
/// object of a module of the tenant, each with this one. `column` names the
/// object, or its table.
pub fn rows_in_modules(
    settings: &SettingsState,
    table: &str,
    column: &str,
) -> HashMap<String, String> {
    let rows = settings.get(table).into_iter().flatten();
    rows.filter_map(|row| {
        let module = module_of(row[column].as_str()?)?;
        Some((row["id"].as_str()?.to_owned(), module.to_owned()))
    })
    .collect()
}

/// Full name of the table of an object. `None` if these are not its keys.
pub fn name_of_table(module: &str, key: &str) -> Option<String> {
    // The schema has a prefix too, and PostgreSQL would cut a longer name.
    (is_name(module, 60) && is_name(key, MAX_LENGTH) && !is_reserved(key))
        .then(|| format!("{OWN_PREFIX}{module}.{key}"))
}

impl Object {
    /// Full name of its table. `None` if its keys are not those of an object.
    pub fn table(&self) -> Option<String> {
        name_of_table(&self.module, &self.key)
    }

    /// Always the same for the same object with the same names. `reference` is
    /// the language that takes the place of those it has no name in.
    pub fn told(&self, reference: Language) -> Option<&'static Own> {
        let table = self.table()?;
        let known = Known {
            one: in_all_languages(&self.labels, reference),
            several: in_all_languages(&self.plurals, reference),
            table,
        };
        // Nothing can be left half-written there.
        let mut told = TOLD.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(own) = told.get(&known) {
            return Some(own);
        }
        let own: &'static Own = Box::leak(Box::new(own(self, &known)));
        told.insert(known, own);
        Some(own)
    }
}

/// What tells an object from another, whatever the tenant: two of them can have
/// the same, and then it is told once.
#[derive(PartialEq, Eq, Hash)]
struct Known {
    table: String,
    one: [String; 5],
    several: [String; 5],
}

/// Those told so far. They stay until the program stops, as if they were written
/// in it: a few kilobytes for each object, and for each new name given to one.
static TOLD: LazyLock<Mutex<HashMap<Known, &'static Own>>> = LazyLock::new(Mutex::default);

/// The names in every language of the CRM. `reference` takes the place of those
/// that are missing.
pub fn in_all_languages(labels: &Labels, reference: Language) -> [String; 5] {
    let any = labels.iter().next().map_or("", |(_, name)| name);
    let any = labels.get(reference).unwrap_or(any);
    [
        Language::Fr,
        Language::En,
        Language::Es,
        Language::De,
        Language::It,
    ]
    .map(|language| labels.get(language).unwrap_or(any).to_owned())
}

fn text(text: impl Into<String>) -> &'static str {
    Box::leak(text.into().into_boxed_str())
}

/// Those names, for as long as the program runs: to call once for the same ones.
pub fn lasting(texts: &[String; 5]) -> Names {
    let [fr, en, es, de, it] = texts.each_ref().map(|name| text(name.as_str()));
    Names::new(fr, en, es, de, it)
}

fn own(object: &Object, known: &Known) -> Own {
    let name = text(format!("{OWN_PREFIX}{}:{}", object.module, object.key));
    let table_name = text(known.table.as_str());
    let (one, several) = (lasting(&known.one), lasting(&known.several));
    let named = |what: &str| text(format!("{name}.{what}"));
    let read = Permission::new(named("read"));
    let write = Permission::needing(named("write"), read);
    let permissions = [
        read,
        write,
        Permission::needing(named("archive"), read),
        Permission::needing(named("merge"), read),
    ];
    let event = |what, names| EventType::declared(named(what), names, &[]);
    let updated = event("updated", UPDATED);
    let events: &'static [EventType] = Box::leak(Box::new([
        event("created", CREATED),
        updated,
        event("archived", ARCHIVED),
        event("restored", RESTORED),
        event("merged", MERGED),
        event("anonymised", ANONYMISED),
        event("kept", KEPT),
    ]));
    let table = Table {
        target: table_name,
        names: several,
        one,
        columns: COLUMNS,
        name: table_name,
        object: table_name,
        read,
        owner: None,
        people: false,
    };
    let supplied = |key, names, aside, shows| Supplied {
        key,
        names,
        screen: name,
        read: None,
        aside,
        past: true,
        shows,
        fields: None,
    };
    Own {
        object: OwnObject {
            module: text(object.module.as_str()),
            object: ObjectType {
                name,
                names: one,
                table: table_name,
                list: None,
                id: "id",
                title: &["name"],
                links: &[(IN_CHARGE.key, "user")],
                fields: COLUMNS,
                archivable: true,
                parts: &[],
                properties: Some(table.properties()),
                events,
            },
            table: ObjectTable {
                object: name,
                names: several,
                adds: None,
                read,
                fields: SHOWN,
                values: None,
                parts: &[],
            },
            assignment: Assignment {
                object: name,
                table: table_name,
                column: IN_CHARGE.key,
                changed: updated,
                read,
                write,
            },
            permissions,
            screen: Screen {
                key: name,
                names: one,
                object: Some(name),
            },
            supplied: vec![
                Supplied {
                    fields: Some(table_name),
                    ..supplied(
                        "records.properties",
                        Names::new(
                            "Champs ajoutés",
                            "Added fields",
                            "Campos añadidos",
                            "Hinzugefügte Felder",
                            "Campi aggiunti",
                        ),
                        false,
                        Shows::Properties,
                    )
                },
                supplied("records.owner", IN_CHARGE.names, false, Shows::Owner),
                supplied(
                    "records.workflows",
                    Names::new(
                        "Workflows",
                        "Workflows",
                        "Workflows",
                        "Workflows",
                        "Workflow",
                    ),
                    false,
                    Shows::Part,
                ),
                supplied(
                    "records.relations",
                    Names::new(
                        "Liaisons",
                        "Relations",
                        "Relaciones",
                        "Beziehungen",
                        "Relazioni",
                    ),
                    false,
                    Shows::Part,
                ),
                supplied(
                    "records.history",
                    Names::new(
                        "Historique",
                        "History",
                        "Historial",
                        "Verlauf",
                        "Cronologia",
                    ),
                    true,
                    Shows::History,
                ),
            ],
        },
        table,
    }
}

/// Those of the tenant, the oldest first. Not what is archived, alone or with its
/// module: this is what hides it from the rest of the program.
pub async fn find_all(tx: &mut TenantTx) -> Result<Vec<Object>> {
    Ok(sqlx::query_as(
        "SELECT * FROM schemas.objects
         WHERE NOT schemas.is_archived('m_' || module || '.' || key) ORDER BY id",
    )
    .fetch_all(tx.conn())
    .await?)
}

/// The same with what is archived: its keys stay taken.
pub async fn find_every(tx: &mut TenantTx) -> Result<Vec<Object>> {
    Ok(sqlx::query_as("SELECT * FROM schemas.objects ORDER BY id")
        .fetch_all(tx.conn())
        .await?)
}

/// The same, told to the program.
pub async fn all(tx: &mut TenantTx) -> Result<Vec<&'static Own>> {
    let objects = find_all(tx).await?;
    if objects.is_empty() {
        return Ok(Vec::new());
    }
    let reference = culture::reference(tx).await?.language();
    Ok(objects.iter().filter_map(|o| o.told(reference)).collect())
}

/// The types of record that are archived, then those that are gone: what the
/// history of the settings knows of these is their name.
pub async fn former(tx: &mut TenantTx) -> Result<Vec<&'static ObjectType>> {
    let mut all = find_every(tx).await?;
    let known = all.len();
    let gone: Vec<sqlx::types::Json<Object>> = sqlx::query_scalar(
        "SELECT DISTINCT ON (h.data ->> 'module', h.data ->> 'key') h.data
         FROM schemas.objects_history h
         WHERE NOT EXISTS (SELECT FROM schemas.objects o
                           WHERE o.module = h.data ->> 'module' AND o.key = h.data ->> 'key')
         ORDER BY h.data ->> 'module', h.data ->> 'key', h.tracking_id DESC",
    )
    .fetch_all(tx.conn())
    .await?;
    all.extend(gone.into_iter().map(|object| object.0));
    let reference = culture::reference(tx).await?.language();
    let told = all.iter().enumerate().filter_map(|(i, object)| {
        let own = object.told(reference)?;
        Some(if i < known {
            &own.object.object
        } else {
            without_table(&own.object.object)
        })
    });
    Ok(told.collect())
}

/// The same type of record once its table is gone: nothing is left to read there.
fn without_table(object: &'static ObjectType) -> &'static ObjectType {
    static GONE: LazyLock<Mutex<HashMap<usize, &'static ObjectType>>> =
        LazyLock::new(Mutex::default);
    // Nothing can be left half-written there.
    let mut gone = GONE.lock().unwrap_or_else(PoisonError::into_inner);
    let place = std::ptr::from_ref(object).addr();
    gone.entry(place).or_insert_with(|| {
        Box::leak(Box::new(ObjectType {
            title: &[],
            links: &[],
            fields: &[],
            archivable: false,
            properties: None,
            ..*object
        }))
    })
}

/// Every table with properties: those of the program, then the objects of the
/// tenant and what it linked to any object.
pub async fn tables(tx: &mut TenantTx, known: &'static [Table]) -> Result<Vec<&'static Table>> {
    let own = all(tx).await?.into_iter().map(|own| &own.table);
    let linked = linked::all(tx, known).await?.into_iter();
    let linked = linked.map(|own| &own.table);
    Ok(known.iter().chain(own).chain(linked).collect())
}

/// Adds a text to an object of a tenant, or to another table that has properties.
pub async fn add_text(
    tx: &mut TenantTx,
    known: &'static [Table],
    target: &str,
    key: &str,
    labels: Labels,
) -> Result<()> {
    let tables = tables(tx, known).await?;
    let table = tables.iter().find(|table| table.target == target);
    let schema = store::ensure(tx, table.ok_or(Error::NotFound)?).await?;
    let field = json!({ "key": key, "labels": labels, "type": FieldType::Text });
    store::add_field(tx, &tables, schema.id, serde_json::from_value(field)?).await?;
    Ok(())
}

/// Those of some settings.
pub fn rows(settings: &SettingsState) -> Vec<Object> {
    let rows = settings.get(OBJECTS).into_iter().flatten();
    rows.filter_map(|row| Object::deserialize(row).ok())
        .collect()
}

fn told(settings: &SettingsState) -> Vec<&'static Own> {
    let objects = rows(settings).into_iter();
    objects.filter_map(|o| o.told(Language::En)).collect()
}

/// Every table with properties there is in one of these settings.
pub fn tables_in(known: &'static [Table], settings: &[&SettingsState]) -> Vec<&'static Table> {
    let mut tables: Vec<_> = known.iter().collect();
    let mut add = |table: &'static Table| {
        if !tables.iter().any(|known| known.name == table.name) {
            tables.push(table);
        }
    };
    let own = settings.iter().flat_map(|settings| told(settings));
    own.for_each(|own| add(&own.table));
    for settings in settings {
        let linked = linked::told(settings, &objects(known, settings)).into_iter();
        linked.for_each(|linked| add(&linked.table));
    }
    tables
}

/// The tables that something can be linked to in some settings.
pub fn objects(known: &'static [Table], settings: &SettingsState) -> Vec<&'static Table> {
    let own = told(settings).into_iter().map(|own| &own.table);
    let known = known.iter().filter(|table| table.owner.is_none());
    known.chain(own).collect()
}

fn missing<'a>(from: &'a SettingsState, others: &SettingsState) -> Vec<&'a serde_json::Value> {
    let others = others.get(OBJECTS).map_or(&[][..], Vec::as_slice);
    let same = |a: &serde_json::Value, b: &serde_json::Value| {
        a["module"] == b["module"] && a["key"] == b["key"]
    };
    let rows = from.get(OBJECTS).into_iter().flatten();
    rows.filter(|row| !others.iter().any(|other| same(row, other)))
        .collect()
}

fn names_of(rows: Vec<&serde_json::Value>) -> Vec<String> {
    let objects = rows
        .into_iter()
        .filter_map(|row| Object::deserialize(row).ok());
    objects.filter_map(|object| object.table()).collect()
}

/// The statements that make the tables of the objects that `before` does not
/// have.
pub fn made(before: &SettingsState, after: &SettingsState) -> Vec<String> {
    let made = names_of(missing(after, before));
    made.iter().flat_map(|table| create(table)).collect()
}

/// Those that take away the tables of the objects that `after` no longer has.
pub fn gone(before: &SettingsState, after: &SettingsState) -> Vec<String> {
    let gone = names_of(missing(before, after));
    gone.iter().flat_map(|table| take_away(table)).collect()
}

/// The statements that take away such a table, with all that goes with it.
pub fn take_away(table: &str) -> [String; 3] {
    [
        format!("DROP TABLE {table}_history, {table};"),
        format!("DROP FUNCTION {table}_inner(uuid);"),
        format!("DROP FUNCTION {table}_open();"),
    ]
}

/// The same table as an account has, for what every object has.
pub fn create(table: &str) -> [String; 4] {
    let (schema, _) = table.split_once('.').unwrap_or_default();
    [
        format!("CREATE SCHEMA IF NOT EXISTS {schema};"),
        format!(
            "CREATE TABLE {table} (
 id uuid PRIMARY KEY,
 name text NOT NULL,
 assigned_user_id uuid REFERENCES kernel.members (user_id),
 version int NOT NULL DEFAULT 1,
 created_at timestamptz NOT NULL DEFAULT now(),
 updated_at timestamptz NOT NULL DEFAULT now(),
 archived_at timestamptz,
 anonymised_at timestamptz,
 anonymised_by text
);"
        ),
        format!(
            "CREATE INDEX ON {table} (lower(name), id);
CREATE INDEX ON {table} (assigned_user_id);"
        ),
        format!(
            "SELECT kernel.track_table({0}), kernel.guard_records({0});
SELECT kernel.allow_inner({0});
CREATE TRIGGER refuse_anonymised BEFORE UPDATE OR DELETE ON {table}
 FOR EACH ROW EXECUTE FUNCTION kernel.refuse_anonymised();",
            quoted(table)
        ),
    ]
}

/// The latest records of each object, without anything typed by hand: it could
/// say something of a real person. Nobody is in charge there. Those that came
/// with a module are already in the copy, that gets them with its settings: they
/// say nothing of anyone, and can be used to try the module.
pub fn copied(settings: &SettingsState, objects: &[&Table]) -> Vec<CopiedTable> {
    let mut tables = Vec::new();
    for own in told(settings) {
        let table = &own.table;
        let name = table.name;
        let mut records = CopiedTable::new(name)
            .records(format!(
                "SELECT id FROM {name} ORDER BY created_at DESC, id LIMIT 1000"
            ))
            .only(format!(
                "{name}.id NOT IN (SELECT (h.data ->> 'record_id')::uuid FROM {REFERENCE}_history h)"
            ))
            .mask(Mask::Text(NAME.key))
            .mask(Mask::Empty(IN_CHARGE.key.to_owned()));
        for column in table.free_columns(settings) {
            records = records.mask(Mask::Empty(column));
        }
        tables.push(table.with_links(records, settings, objects));
        let inner = table.inner_tables(settings).into_iter();
        let inner = inner.filter(|inner| !inner.free && inner.target.is_none());
        tables.extend(inner.map(|inner| CopiedTable::new(inner.name)));
        // Only towards what is copied too.
        tables.extend(table.inner_links(settings, objects));
    }
    tables
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(module: &str, key: &str) -> Object {
        let name = |name: &str| Labels::from_iter([(Language::Fr, name.to_owned())]);
        Object {
            id: Uuid::nil(),
            module: module.to_owned(),
            key: key.to_owned(),
            labels: name("Affaire"),
            plurals: name("Affaires"),
            retention_years: None,
            retention_from: None,
        }
    }

    #[test]
    fn only_a_key_makes_a_table() {
        let table = |module, key| object(module, key).table();
        assert_eq!(table("sales", "deal").as_deref(), Some("m_sales.deal"));
        assert_eq!(table("sales2", "order").as_deref(), Some("m_sales2.order"));
        for (module, key) in [
            ("sales", ""),
            ("", "deal"),
            ("sales", "Deal"),
            ("sales", "2deal"),
            ("sales", "deal; DROP TABLE x"),
            ("sales\"", "deal"),
            ("sales", "deal.x"),
            ("sales", "x_deal"),
            ("sales", "deal_history"),
            ("sales", "deal_inner"),
            ("sales", &"d".repeat(41)),
        ] {
            assert_eq!(table(module, key), None, "{module} {key}");
            assert!(object(module, key).told(Language::Fr).is_none());
        }
    }

    #[test]
    fn an_object_is_told_once() {
        let deal = object("sales", "deal").told(Language::Fr).unwrap();
        let again = object("sales", "deal").told(Language::Fr).unwrap();
        assert!(std::ptr::eq(deal, again));
        assert_eq!(deal.object.object.name, "m_sales:deal");
        assert_eq!(deal.object.object.names.de, "Affaire");
        assert_eq!(deal.object.permissions[1].name(), "m_sales:deal.write");
        assert_eq!(module_of(deal.table.target), Some("sales"));
        assert_eq!(module_of("accounts.addresses"), None);
        assert_eq!(module_of("contacts"), None);
        let mut renamed = object("sales", "deal");
        renamed.labels = Labels::from_iter([(Language::Fr, "Vente".to_owned())]);
        let renamed = renamed.told(Language::Fr).unwrap();
        assert_eq!(renamed.object.object.names.fr, "Vente");
        assert_eq!(renamed.table.name, deal.table.name);
    }
}
