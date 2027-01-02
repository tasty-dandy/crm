//! The standards that every table of records follows. Its place in the
//! [`structure`](crate::structure) of its module tells which: an object of its
//! own, or a part of one. [`Follower`] is the third. The values of lists, and the inner
//! tables of the properties, are not records and follow none.
//!
//! What the code tells is checked when the program starts, and the columns
//! when a database is opened.

use std::sync::Arc;

use sqlx::PgConnection;

use crate::events::ObjectType;
use crate::structure::ObjectTable;
use crate::{Module, RegistryError};

/// Of every object, besides its name and the person in charge.
const DATES: [&str; 3] = ["created_at", "updated_at", "archived_at"];

/// A table whose rows each follow a record of any type, that of a tenant included: no
/// key of the database can lead there. They have no page, no name and nobody in charge:
/// the history of the record tells their events, which name it among what they are
/// about.
#[derive(Clone, Copy, Debug)]
pub struct Follower {
    /// Type of object of its rows.
    pub object: &'static str,
    /// Full name of the table.
    pub table: &'static str,
    /// The columns with the type of the record, and its id: several for what follows
    /// more than one.
    pub to: &'static [(&'static str, &'static str)],
}

enum Standard {
    /// Exists on its own, with a page and a list. It has a name, someone in
    /// charge or nobody, its dates, and a history of its own.
    Object {
        name: &'static [&'static str],
        in_charge: &'static str,
    },
    /// Always inside a record, whose history tells its changes.
    Linked {
        owner: &'static str,
        /// Table of the record.
        to: &'static str,
    },
    Follower(&'static Follower),
}

/// The tables of records that a module declares, each with its standard. Fails
/// if one follows none, or lacks what the code has to tell.
fn declared(module: &dyn Module) -> Result<Vec<(&'static str, Standard)>, RegistryError> {
    let shown = module.structure().map_or(&[][..], |told| told.tables);
    let mut tables = Vec::new();
    for object in module.objects().iter().filter(|o| o.list.is_none()) {
        if (module.settings().iter()).any(|settings| settings.name() == object.table) {
            continue;
        }
        if module.unlocked().contains(&object.table) {
            continue;
        }
        let mut followers = module.followers().iter();
        if let Some(follower) = followers.find(|follower| follower.table == object.table) {
            tables.push((object.table, Standard::Follower(follower)));
            continue;
        }
        let place = shown.iter().find(|table| table.object == object.name);
        let place = place.ok_or(RegistryError::NoStandard(object.table.to_owned()))?;
        tables.push((object.table, as_object(module, object)?));
        for part in object.parts {
            if !place.has_part(part.field) {
                return Err(RegistryError::NoStandard(part.table.to_owned()));
            }
            let linked = Standard::Linked {
                owner: part.owner,
                to: object.table,
            };
            tables.push((part.table, linked));
        }
    }
    Ok(tables)
}

fn as_object(module: &dyn Module, object: &ObjectType) -> Result<Standard, RegistryError> {
    let lacks = |what: &str| RegistryError::Substandard {
        table: object.table,
        standard: "an object",
        lacks: what.to_owned(),
    };
    if object.title.is_empty() {
        return Err(lacks("a name: tell its columns in `title`"));
    }
    if !object.archivable {
        return Err(lacks("archiving: make it `archivable`"));
    }
    let mut assignments = module.assignments().iter();
    let in_charge = assignments.find(|assignment| assignment.table == object.table);
    let in_charge = in_charge.ok_or(lacks("someone in charge: add it to `assignments()`"))?;
    Ok(Standard::Object {
        name: object.title,
        in_charge: in_charge.column,
    })
}

impl ObjectTable {
    fn has_part(&self, field: &str) -> bool {
        self.parts.iter().any(|part| part.field == field)
    }
}

/// Refuses a module whose tables do not say their standard, or that does not say what a merge
/// does to them. `modules`: all of them.
pub(crate) fn check(module: &dyn Module, modules: &[Arc<dyn Module>]) -> Result<(), RegistryError> {
    let declared = declared(module)?;
    let objects = objects(modules)?;
    let of_name = |name: &str| {
        let mut all = modules.iter().flat_map(|module| module.objects());
        all.any(|object| object.name == name && objects.contains(&object.table))
    };
    let mut leading: Vec<(&str, &str)> = Vec::new();
    for (table, standard) in &declared {
        match standard {
            Standard::Object { .. } => {}
            Standard::Linked { owner, .. } => leading.push((table, owner)),
            Standard::Follower(follower) => {
                leading.extend(follower.to.iter().map(|(_, id)| (*table, *id)));
            }
        }
    }
    for object in module.objects() {
        let parts = object.parts.iter().map(|part| (part.table, part.links));
        for (table, links) in parts.chain([(object.table, object.links)]) {
            let links = links.iter().filter(|(_, to)| of_name(to));
            leading.extend(links.map(|(column, _)| (table, *column)));
        }
    }
    match leading.into_iter().find(|one| !holds(module, *one)) {
        Some((table, column)) => Err(RegistryError::UntoldHolding {
            table: table.to_owned(),
            column: column.to_owned(),
        }),
        None => Ok(()),
    }
}

/// The tables of all the types of record of the program.
fn objects(modules: &[Arc<dyn Module>]) -> Result<Vec<&'static str>, RegistryError> {
    let mut all = Vec::new();
    for module in modules {
        let declared = declared(module.as_ref())?.into_iter();
        let objects = declared.filter(|(_, one)| matches!(one, Standard::Object { .. }));
        all.extend(objects.map(|(table, _)| table));
    }
    Ok(all)
}

/// The module says what becomes of this column when two records are merged.
fn holds(module: &dyn Module, (table, column): (&str, &str)) -> bool {
    let mut all = module.holdings().iter();
    all.any(|one| one.table == table && one.column == column)
}

/// The same once its tables are there: a column that leads to a type of record, or that is
/// called as if it did. What a tenant adds is not its own: the schemas see to it.
pub(crate) async fn check_holdings(
    tx: &mut PgConnection,
    module: &dyn Module,
    modules: &[Arc<dyn Module>],
) -> Result<(), RegistryError> {
    let found: Vec<(String, String)> = sqlx::query_as(
        "SELECT n.nspname || '.' || c.relname, a.attname::text
         FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
             JOIN pg_attribute a ON a.attrelid = c.oid AND a.attnum > 0 AND NOT a.attisdropped
         WHERE n.nspname = $1 AND c.relkind IN ('r', 'p') AND a.atttypid = 'uuid'::regtype
           -- What tells the past does not change.
           AND NOT EXISTS (SELECT FROM pg_trigger t
                           WHERE t.tgrelid = c.oid AND t.tgname = 'append_only')
           -- Nor the settings, where a record is something else.
           AND NOT EXISTS (SELECT FROM pg_trigger t
                           WHERE t.tgrelid = c.oid
                             AND t.tgfoid = 'kernel.refuse_locked_settings'::regproc)
           -- Nor the columns and the tables of values that a tenant adds.
           AND NOT starts_with(a.attname::text, 'x_')
           AND NOT EXISTS (SELECT FROM pg_trigger t
                           WHERE t.tgrelid = c.oid
                             AND t.tgfoid = 'kernel.track_inner'::regproc)
           AND (a.attname IN ('record_id', 'object_id') OR EXISTS (
               SELECT FROM pg_constraint k
                   JOIN pg_class t ON t.oid = k.confrelid
                   JOIN pg_namespace tn ON tn.oid = t.relnamespace
               WHERE k.conrelid = c.oid AND k.contype = 'f' AND a.attnum = ANY (k.conkey)
                 AND tn.nspname || '.' || t.relname = ANY ($2)))
         ORDER BY 1, 2",
    )
    .bind(module.name())
    .bind(objects(modules)?)
    .fetch_all(tx)
    .await?;
    let mut found = found.into_iter();
    match found.find(|(table, column)| !holds(module, (table, column))) {
        Some((table, column)) => Err(RegistryError::UntoldHolding { table, column }),
        None => Ok(()),
    }
}

#[derive(sqlx::FromRow)]
struct Table {
    /// Full name.
    name: String,
    columns: Vec<String>,
    /// Those that cannot be empty.
    required: Vec<String>,
    /// Columns that lead to another table, and this table.
    links: Vec<String>,
}

/// Refuses a module with a table of records that follows no standard, or lacks
/// a column that its standard gives.
pub(crate) async fn check_tables(
    tx: &mut PgConnection,
    module: &dyn Module,
) -> Result<(), RegistryError> {
    let declared = declared(module)?;
    let tables: Vec<Table> = sqlx::query_as(
        "SELECT n.nspname || '.' || c.relname AS name,
                ARRAY(SELECT a.attname::text FROM pg_attribute a
                      WHERE a.attrelid = c.oid AND a.attnum > 0 AND NOT a.attisdropped) AS columns,
                ARRAY(SELECT a.attname::text FROM pg_attribute a
                      WHERE a.attrelid = c.oid AND a.attnum > 0 AND a.attnotnull) AS required,
                ARRAY(SELECT a.attname || ' ' || tn.nspname || '.' || t.relname
                      FROM pg_constraint k
                      JOIN pg_attribute a ON a.attrelid = c.oid AND a.attnum = k.conkey[1]
                      JOIN pg_class t ON t.oid = k.confrelid
                      JOIN pg_namespace tn ON tn.oid = t.relnamespace
                      WHERE k.conrelid = c.oid AND k.contype = 'f'
                        AND cardinality(k.conkey) = 1) AS links
         FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
         WHERE n.nspname = $1 AND c.relkind IN ('r', 'p')
           -- The tables of records are guarded as such.
           AND EXISTS (SELECT FROM pg_trigger g
                       WHERE g.tgrelid = c.oid
                         AND g.tgfoid = 'kernel.refuse_locked_records'::regproc)
           -- The inner tables are too, but are a part of the properties.
           AND NOT EXISTS (SELECT FROM pg_trigger i
                           WHERE i.tgrelid = c.oid AND i.tgfoid = 'kernel.track_inner'::regproc)
         ORDER BY name",
    )
    .bind(module.name())
    .fetch_all(tx)
    .await?;
    for table in tables {
        let known = declared.iter().find(|(name, _)| *name == table.name);
        let Some((name, standard)) = known else {
            return Err(RegistryError::NoStandard(table.name));
        };
        table.check(name, standard)?;
    }
    Ok(())
}

impl Table {
    fn check(&self, table: &'static str, standard: &Standard) -> Result<(), RegistryError> {
        let has = |columns: &[String], column: &str| columns.iter().any(|known| known == column);
        match standard {
            Standard::Object { name, in_charge } => {
                let lacks = |lacks: String| RegistryError::Substandard {
                    table,
                    standard: "an object",
                    lacks,
                };
                let mut expected = name.iter().chain([in_charge]).chain(&DATES);
                if let Some(missing) = expected.find(|column| !has(&self.columns, column)) {
                    return Err(lacks(format!("the column {missing}")));
                }
                if has(&self.required, in_charge) {
                    return Err(lacks(format!(
                        "the choice of nobody: {in_charge} is NOT NULL"
                    )));
                }
            }
            Standard::Follower(Follower { to, .. }) => {
                for column in to.iter().flat_map(|to| [to.0, to.1]) {
                    if !has(&self.required, column) {
                        return Err(RegistryError::Substandard {
                            table,
                            standard: "a follower",
                            lacks: format!("what it follows: {column} must be NOT NULL"),
                        });
                    }
                }
            }
            Standard::Linked { owner, to } => {
                if !has(&self.required, owner) || !has(&self.links, &format!("{owner} {to}")) {
                    return Err(RegistryError::Substandard {
                        table,
                        standard: "a linked table",
                        lacks: format!("its link: {owner} must be NOT NULL and refer to {to}"),
                    });
                }
            }
        }
        Ok(())
    }
}
