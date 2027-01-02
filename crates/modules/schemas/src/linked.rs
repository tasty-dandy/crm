//! The tables that the modules of each tenant link to an object: one of theirs,
//! or one of a module of the program that they need. They follow the standard
//! « Table liée », and what an account knows of its own is left as it is.
//!
//! As in `own`, the name of a table comes from [`Linked::table`] and nowhere
//! else: what is made with it goes in SQL statements as it is.

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex, PoisonError};

use crm_kernel::culture::{self, Labels, Language};
use crm_kernel::events::{Column, Part};
use crm_kernel::structure::{PartLook, PartTable};
use crm_kernel::{
    CopiedTable, Mask, OWN_PREFIX, OwnPart, OwnRights, Permission, Result, SettingsState, TenantTx,
    auth, quoted,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use ts_rs::TS;
use uuid::Uuid;

use crate::Table;
use crate::own::{self, MAX_LENGTH, in_all_languages, lasting};

/// Full name of the table.
pub const LINKED: &str = "schemas.linked_tables";

/// The column of a row that leads to its record.
pub const OWNER: &str = "record_id";

/// The one that leads to the row of another linked table, for what only some of them have.
pub const ROW: &str = "row_id";

/// Between the object and the key, in the name of a table.
const BETWEEN: &str = "__";

/// Starts the name of a table linked to an object of the program.
const PROGRAM: &str = "base";

/// How many rows a record has there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, TS)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
#[ts(export, rename = "LinkedTableKind")]
pub enum Kind {
    /// Any number.
    Lines,
    /// One at most: what only the records that meet its guard have.
    Specialization,
}

/// A table that the tenant linked to an object.
#[derive(Clone, Debug, Deserialize, sqlx::FromRow)]
pub struct Linked {
    pub id: Uuid,
    /// Key of the module that has it.
    pub module: String,
    /// Name of the object in the schemas: `accounts`, or `m_sales.deal`.
    pub object: String,
    pub key: String,
    /// Several rows, as well as one of them.
    #[sqlx(json)]
    pub labels: Labels,
    pub kind: Kind,
    /// Key of the one that the records have to meet, for a specialization.
    pub guard: Option<String>,
    /// Full name of the linked table whose rows have it, for a specialization that is not
    /// about the records themselves.
    pub host: Option<String>,
    /// It does not follow the rights of the record, for a specialization: see
    /// [`OwnPart::rights`].
    #[serde(default)]
    pub own_rights: bool,
}

/// What everyone knows of one.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "LinkedTable")]
pub struct Shown {
    /// Key of the module that has it.
    pub module: String,
    /// Name of the object in the schemas: `accounts`, or `m_sales.deal`.
    pub object: String,
    /// Among all that the object has.
    pub key: String,
    /// Several rows, as well as one of them.
    pub labels: Labels,
    /// Its name, in the schemas and in the events.
    pub table: String,
    pub kind: Kind,
    /// Key of the one that the records have to meet, for a specialization.
    pub guard: Option<String>,
    /// Name in the schemas of the linked table whose rows have it, for a specialization that
    /// is not about the records themselves. Its guard is then about these rows.
    pub host: Option<String>,
    /// It has rights of its own, instead of those of the record.
    pub own_rights: bool,
    /// Whoever sees a record sees what it has there. Always when it follows the record.
    pub can_read: bool,
    /// The same for whoever changes a record.
    pub can_write: bool,
}

impl Shown {
    /// For whoever asks.
    pub fn of(tx: &TenantTx, linked: Linked) -> Self {
        let table = linked.table().filter(|_| linked.own_rights);
        let rights = table.as_deref().map(rights_of);
        let (read, write) = rights.unzip();
        let can = |right: Option<String>| right.is_none_or(|name| tx.allows_named(&name));
        Self {
            can_read: can(read),
            can_write: can(write),
            table: linked.table().unwrap_or_default(),
            module: linked.module,
            object: linked.object,
            key: linked.key,
            labels: linked.labels,
            kind: linked.kind,
            guard: linked.guard,
            host: linked.host,
            own_rights: linked.own_rights,
        }
    }
}

/// A linked table of a tenant, for the kernel and for this module.
#[derive(Debug)]
pub struct OwnTable {
    pub part: OwnPart,
    pub table: Table,
    pub kind: Kind,
    /// Key of the one that the records have to meet, for a specialization.
    pub guard: Option<&'static str>,
    /// Full name of the linked table whose rows have it, if it is not for the records.
    pub host: Option<&'static str>,
    /// To change what it has: that of the record, unless it has rights of its own.
    pub write: Permission,
}

impl OwnTable {
    /// Whether whoever asks may know of it.
    pub fn is_seen(&self, tx: &TenantTx) -> bool {
        self.part.is_seen(tx)
    }
}

/// Names of the permissions to see and to change what this table has, when it has its own.
pub fn rights_of(table: &str) -> (String, String) {
    let name = table.replacen('.', ":", 1);
    (format!("{name}.read"), format!("{name}.write"))
}

/// The permission to change what this one lets see: an object names them both the same way.
pub fn write_of(read: Permission) -> &'static str {
    let object = read.name().strip_suffix(".read").unwrap_or(read.name());
    lasting_name(format!("{object}.write"))
}

/// The same name, for as long as the program runs. It is only kept once.
pub fn lasting_name(name: String) -> &'static str {
    static KNOWN: LazyLock<Mutex<HashSet<&'static str>>> = LazyLock::new(Mutex::default);
    // Nothing can be left half-written there.
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(known) = known.get(name.as_str()) {
        return known;
    }
    let name: &'static str = Box::leak(name.into_boxed_str());
    known.insert(name);
    name
}

impl Linked {
    /// Full name of its table. `None` if its keys do not make one.
    pub fn table(&self) -> Option<String> {
        let Self { module, key, .. } = self;
        let object = match self.object.split_once('.') {
            // In the schema of the module already.
            Some((schema, object)) => {
                let own = schema.strip_prefix(OWN_PREFIX) == Some(module.as_str());
                object_key(object).filter(|_| own)?.to_owned()
            }
            None => format!("{PROGRAM}{BETWEEN}{}", object_key(&self.object)?),
        };
        if !own::is_name(module, 60) || !own::is_name(key, MAX_LENGTH) {
            return None;
        }
        let name = short(&object, key);
        (!own::is_reserved(&name)).then(|| format!("{OWN_PREFIX}{module}.{name}"))
    }

    /// Always the same for the same one with the same names, as an object is.
    /// `object` is the table that it is linked to.
    fn told(&self, object: &Table, reference: Language) -> Option<&'static OwnTable> {
        let known = Known {
            table: self.table()?,
            object: object.name.to_owned(),
            labels: in_all_languages(&self.labels, reference),
            owner: in_all_languages(&object.one.into(), reference),
            kind: self.kind,
            guard: self.guard.clone(),
            host: self.host.clone(),
            own_rights: self.own_rights,
        };
        // Nothing can be left half-written there.
        let mut told = TOLD.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(own) = told.get(&known) {
            return Some(own);
        }
        let own: &'static OwnTable = Box::leak(Box::new(self.tell(object, &known)));
        told.insert(known, own);
        Some(own)
    }

    fn tell(&self, object: &Table, known: &Known) -> OwnTable {
        let text = |text: &str| -> &'static str { Box::leak(text.to_owned().into_boxed_str()) };
        let (name, names) = (text(&known.table), lasting(&known.labels));
        let rights = self.own_rights.then(|| {
            let (read, write) = rights_of(name);
            let read = Permission::needing(text(&read), object.read);
            let write = Permission::needing(text(&write), read);
            OwnRights { read, write }
        });
        let table = Table {
            target: name,
            names,
            one: names,
            columns: &[],
            name,
            object: object.name,
            read: rights.map_or(object.read, |rights| rights.read),
            owner: Some(Column {
                key: OWNER,
                names: object.one,
            }),
            people: object.people,
        };
        let field = text(&self.key);
        let host = self.host.as_deref().map(text);
        OwnTable {
            part: OwnPart {
                module: text(&self.module),
                to: object.name,
                part: Part {
                    field,
                    names,
                    table: name,
                    owner: OWNER,
                    columns: &[],
                    links: &[],
                    properties: Some(table.properties()),
                },
                table: PartTable {
                    field,
                    fields: &[],
                    look: match (self.kind, host) {
                        (Kind::Lines, _) => PartLook::Table(names),
                        (Kind::Specialization, None) => PartLook::Specialization(names),
                        (Kind::Specialization, Some(host)) => PartLook::RowSpecialization {
                            host,
                            column: ROW,
                            names,
                        },
                    },
                },
                rights,
            },
            write: rights.map_or(Permission::new(write_of(object.read)), |rights| {
                rights.write
            }),
            table,
            kind: self.kind,
            guard: self.guard.as_deref().map(text),
            host,
        }
    }
}

fn object_key(key: &str) -> Option<&str> {
    own::is_name(key, MAX_LENGTH).then_some(key)
}

/// A name that a table can have: a long one is cut, with a mark that tells it
/// from the others.
fn short(object: &str, key: &str) -> String {
    let name = format!("{object}{BETWEEN}{key}");
    if name.len() <= MAX_LENGTH {
        return name;
    }
    let mark = Sha256::digest(format!("{object}.{key}"));
    let mark: String = mark[..4].iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{}_{mark}", &name[..MAX_LENGTH - mark.len() - 1])
}

/// What tells a table from another, whatever the tenant.
#[derive(PartialEq, Eq, Hash)]
struct Known {
    table: String,
    object: String,
    labels: [String; 5],
    owner: [String; 5],
    kind: Kind,
    guard: Option<String>,
    host: Option<String>,
    own_rights: bool,
}

/// Those told so far: see that of the objects.
static TOLD: LazyLock<Mutex<HashMap<Known, &'static OwnTable>>> = LazyLock::new(Mutex::default);

/// Those of the tenant, the oldest first. As for the objects, not what is
/// archived.
pub async fn find_all(tx: &mut TenantTx) -> Result<Vec<Linked>> {
    let all = sqlx::query_as(
        "SELECT * FROM schemas.linked_tables
         WHERE archived_at IS NULL AND NOT schemas.is_archived('m_' || module || '.')
             AND NOT schemas.is_archived(object) ORDER BY id",
    );
    let mut all: Vec<Linked> = all.fetch_all(tx.conn()).await?;
    // Nor what is about the rows of one that is archived.
    let tables: Vec<_> = all.iter().filter_map(Linked::table).collect();
    all.retain(|one| {
        let host = one.host.as_ref();
        host.is_none_or(|host| !host.starts_with(OWN_PREFIX) || tables.contains(host))
    });
    Ok(all)
}

/// Whether the table with this name is one, rather than lines. Nothing is made on it.
pub async fn is_specialization(tx: &mut TenantTx, target: &str) -> Result<bool> {
    let all = find_all(tx).await?;
    let mut all = all.iter().filter(|one| one.kind == Kind::Specialization);
    Ok(all.any(|one| one.table().as_deref() == Some(target)))
}

/// The same with what is archived.
pub async fn find_every(tx: &mut TenantTx) -> Result<Vec<Linked>> {
    let all = sqlx::query_as("SELECT * FROM schemas.linked_tables ORDER BY id");
    Ok(all.fetch_all(tx.conn()).await?)
}

/// The same, told to the program. `known` are the tables of the program.
pub async fn all(tx: &mut TenantTx, known: &'static [Table]) -> Result<Vec<&'static OwnTable>> {
    let linked = find_all(tx).await?;
    if linked.is_empty() {
        return Ok(Vec::new());
    }
    let objects = own::all(tx).await?.into_iter().map(|own| &own.table);
    let objects: Vec<_> = known.iter().chain(objects).collect();
    let reference = culture::reference(tx).await?.language();
    Ok(tell(&linked, &objects, reference))
}

/// The tables linked to this object by the modules of the tenant, that whoever asks may see.
pub async fn linked_to(tx: &mut TenantTx, object: &Table) -> Result<Vec<&'static Table>> {
    let linked = tell(&find_all(tx).await?, &[object], Language::En).into_iter();
    let seen = linked.filter(|own| own.is_seen(tx));
    Ok(seen.map(|own| &own.table).collect())
}

/// Without the specializations.
pub fn only_lines(mut linked: Vec<Linked>) -> Vec<Linked> {
    linked.retain(|one| one.kind == Kind::Lines);
    linked
}

/// The same with what is archived.
pub async fn ever_linked_to(tx: &mut TenantTx, object: &Table) -> Result<Vec<&'static Table>> {
    let linked = tell(&find_every(tx).await?, &[object], Language::En).into_iter();
    Ok(linked.map(|own| &own.table).collect())
}

/// Without those whose object is not there.
pub fn tell(linked: &[Linked], objects: &[&Table], reference: Language) -> Vec<&'static OwnTable> {
    let told = linked.iter().filter_map(|one| {
        let mut objects = objects.iter();
        // Not that of a linked table.
        let object = objects.find(|t| t.owner.is_none() && t.target == one.object)?;
        one.told(object, reference)
    });
    told.collect()
}

/// Those that are about the rows of this linked table.
pub fn about_rows_of(linked: &[Linked], table: &Table) -> Vec<&'static OwnTable> {
    let Some(owner) = &table.owner else {
        return Vec::new();
    };
    let about = linked.iter();
    let about = about.filter(|one| one.host.as_deref() == Some(table.target));
    let told = about.filter_map(|one| {
        // The object of the rows, as far as they tell it.
        let object = Table {
            target: table.target,
            name: table.object,
            object: table.object,
            names: owner.names,
            one: owner.names,
            columns: &[],
            read: table.read,
            owner: None,
            people: table.people,
        };
        one.told(&object, Language::En)
    });
    told.collect()
}

/// Those of some settings, whose objects are among these tables.
pub fn told(settings: &SettingsState, objects: &[&Table]) -> Vec<&'static OwnTable> {
    tell(&rows(settings), objects, Language::En)
}

pub fn rows(settings: &SettingsState) -> Vec<Linked> {
    let rows = settings.get(LINKED).into_iter().flatten();
    rows.filter_map(|row| Linked::deserialize(row).ok())
        .collect()
}

fn missing<'a>(from: &'a SettingsState, others: &SettingsState) -> Vec<(&'a Value, Linked)> {
    let others = rows(others);
    let rows = from.get(LINKED).into_iter().flatten();
    let rows = rows.filter_map(|row| Some((row, Linked::deserialize(row).ok()?)));
    rows.filter(|(_, one)| {
        let same = |other: &Linked| {
            other.module == one.module && other.object == one.object && other.key == one.key
        };
        !others.iter().any(same)
    })
    .collect()
}

/// The statements that give the rights of their own that some specializations now have to the
/// access profiles that could do the same with the record, and take away those that are gone.
/// The roles come with the settings. `known` are the tables of the program.
pub fn followed(
    known: &'static [Table],
    before: &SettingsState,
    after: &SettingsState,
) -> Vec<String> {
    let rights = |state: &SettingsState| -> HashMap<&'static str, &'static str> {
        let objects = own::objects(known, state);
        let all = told(state, &objects).into_iter();
        let all = all.filter_map(|own| Some((own, own.part.rights?)));
        all.flat_map(|(own, rights)| {
            let of = objects.iter().find(|table| table.name == own.part.to);
            let read = of.map_or(own.table.read, |object| object.read);
            [
                (rights.read.name(), read.name()),
                (rights.write.name(), write_of(read)),
            ]
        })
        .collect()
    };
    let (was, now) = (rights(before), rights(after));
    let gone = was.keys().filter(|name| !now.contains_key(*name));
    let new = now.iter().filter(|(name, _)| !was.contains_key(*name));
    let gone = gone.map(|name| auth::profiles_follow(name, None));
    let all = gone.chain(new.map(|(name, like)| auth::profiles_follow(name, Some(like))));
    // The same settings always make the same file.
    let mut all: Vec<_> = all.map(|one| format!("{one};")).collect();
    all.sort();
    all
}

/// The statements that make those that `before` does not have, once their
/// objects are there. `known` are the tables of the program.
pub fn made(known: &[Table], before: &SettingsState, after: &SettingsState) -> Vec<String> {
    let mut made = missing(after, before);
    // Once the tables whose rows they are about are there.
    made.sort_by_key(|(_, one)| one.host.is_some());
    let made = made.into_iter();
    made.filter_map(|(_, one)| {
        let mut known = known.iter().filter(|table| table.owner.is_none());
        let object = match known.find(|table| table.target == one.object) {
            Some(table) => table.name.to_owned(),
            None => one.object.clone(),
        };
        Some(create(&one.table()?, &object, &one))
    })
    .flatten()
    .collect()
}

/// Those that take away the ones that `after` no longer has, before their
/// objects.
pub fn gone(before: &SettingsState, after: &SettingsState) -> Vec<String> {
    let mut gone = missing(before, after);
    gone.sort_by_key(|(_, one)| one.host.is_none());
    let gone = gone.into_iter();
    gone.filter_map(|(_, one)| one.table())
        .flat_map(|table| own::take_away(&table))
        .collect()
}

/// A table with only what the standard asks: the fields are added like those of
/// any other.
pub fn create(table: &str, object: &str, one: &Linked) -> [String; 4] {
    let (schema, _) = table.split_once('.').unwrap_or_default();
    let once = match (one.kind, &one.host) {
        (Kind::Specialization, None) => "UNIQUE ",
        _ => "",
    };
    // It goes away with its row: nothing else has to know of it.
    let row = one.host.as_ref().map(|host| {
        format!(",\n {ROW} uuid NOT NULL UNIQUE REFERENCES {host} (id) ON DELETE CASCADE")
    });
    let row = row.unwrap_or_default();
    // Nothing changes there once the record is anonymised.
    let anonymised = match object.starts_with(OWN_PREFIX) {
        true => format!(
            "
CREATE TRIGGER refuse_anonymised BEFORE INSERT OR UPDATE OR DELETE ON {table}
 FOR EACH ROW EXECUTE FUNCTION kernel.refuse_anonymised({}, '{OWNER}');",
            quoted(object)
        ),
        false => String::new(),
    };
    [
        format!("CREATE SCHEMA IF NOT EXISTS {schema};"),
        format!(
            "CREATE TABLE {table} (
 id uuid PRIMARY KEY,
 {OWNER} uuid NOT NULL REFERENCES {object} (id){row}
);"
        ),
        format!("CREATE {once}INDEX ON {table} ({OWNER});"),
        format!(
            "SELECT kernel.track_table({0}, '{OWNER}'), kernel.guard_records({0});
SELECT kernel.allow_inner({0});{anonymised}",
            quoted(table)
        ),
    ]
}

/// The rows of the records that a copy has. Nothing that was typed by hand: it
/// could say something of a real person.
pub fn copied(settings: &SettingsState, objects: &[&Table]) -> Vec<CopiedTable> {
    let mut tables = Vec::new();
    for OwnTable { table, .. } in told(settings, objects) {
        let free = table.free_columns(settings).into_iter();
        let rows = CopiedTable::new(table.name).part_of(OWNER, table.object);
        let rows = free.fold(rows, |rows, column| rows.mask(Mask::Empty(column)));
        tables.push(table.with_links(rows, settings, objects));
        let inner = table.inner_tables(settings).into_iter();
        let inner = inner.filter(|inner| !inner.free);
        tables.extend(inner.map(|inner| CopiedTable::new(inner.name)));
    }
    tables
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(module: &str, object: &str, key: &str) -> Option<String> {
        let linked = Linked {
            id: Uuid::nil(),
            module: module.to_owned(),
            object: object.to_owned(),
            key: key.to_owned(),
            labels: Labels::from_iter([(Language::Fr, "Lignes".to_owned())]),
            kind: Kind::Lines,
            guard: None,
            host: None,
            own_rights: false,
        };
        linked.table()
    }

    #[test]
    fn a_table_is_in_the_schema_of_its_module() {
        let lines = table("sales", "m_sales.deal", "lines");
        assert_eq!(lines.as_deref(), Some("m_sales.deal__lines"));
        let contracts = table("sales", "accounts", "contracts");
        assert_eq!(
            contracts.as_deref(),
            Some("m_sales.base__accounts__contracts")
        );
        for (module, object, key) in [
            // Only that of the program, or of the same module.
            ("sales", "m_support.ticket", "lines"),
            ("sales", "accounts.addresses", "lines"),
            ("sales", "m_sales.deal", "Lines"),
            ("sales", "m_sales.deal; DROP", "lines"),
            ("sales", "m_sales.deal", "history"),
            ("sales", "", "lines"),
            ("sales", "accounts", ""),
        ] {
            assert_eq!(table(module, object, key), None, "{object} {key}");
        }
    }

    #[test]
    fn rights_of_its_own_are_named_after_its_table() {
        let (read, write) = rights_of("m_sales.base__accounts__terms");
        assert_eq!(read, "m_sales:base__accounts__terms.read");
        assert_eq!(write, "m_sales:base__accounts__terms.write");
        let read = Permission::new(lasting_name(read));
        assert_eq!(write_of(read), write);
        // It is kept once, whoever asks for it.
        assert!(std::ptr::eq(write_of(read), write_of(read)));
    }

    #[test]
    fn long_names_stay_apart() {
        let object = format!("m_sales.{}", "o".repeat(40));
        let (one, other) = (
            table("sales", &object, "lines").unwrap(),
            table("sales", &object, "notes").unwrap(),
        );
        assert_ne!(one, other);
        assert_eq!(one.len(), "m_sales.".len() + MAX_LENGTH);
        assert_eq!(one, table("sales", &object, "lines").unwrap());
    }
}
