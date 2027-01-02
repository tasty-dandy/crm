//! The lists of values, all in the same tables: what an address is used for,
//! the industries, and those that each tenant makes for its own properties.
//! Records hold the key of a value, which never changes.
//!
//! The values of some lists can be parts of others. Archiving one withdraws
//! everything below it from the choices, and the records that have it keep it. A
//! value is never deleted alone, even when nothing has it: it can always be put
//! back, with the same key. It only goes away with its whole list.
//!
//! A module that wants a list adds it to `schemas.lists` in a migration, with
//! its first values, declares its [`ValueList`] with its events
//! ([`value_events!`](crate::value_events)) and its [`ValueList::object`], nests
//! its routes, and calls [`ValueList::check`] before using a value. The column
//! that holds the key has a foreign key like the one of `accounts.addresses`:
//! this is how a value is known to be used.

use std::collections::{HashMap, HashSet};

use axum::extract::{FromRequestParts, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::routing::{get, post, put};
use axum::{Extension, Router};
use chrono::{DateTime, Utc};
use crm_kernel::culture::{self, Labels, Names};
use crm_kernel::events::{Column, EventType, ListKey, ObjectType};
use crm_kernel::http::{Json, Path};
use crm_kernel::{
    Context, Db, Error, Held, Kept, Permission, Reason as Common, Removal, Result, SettingsState,
    TenantTx, actor_name, events, quoted,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::AssertSqlSafe;
use sqlx::types::Json as Jsonb;
use ts_rs::TS;
use uuid::Uuid;

use crate::menus::{self, Locks, Told, ValueState};
use crate::model::{ListInput, ListUpdate, is_key};
use crate::{Reason, WRITE, alike, modules, objects, reference, store};

/// Full name of the table of the values.
pub const VALUES: &str = "schemas.list_values";
/// That of the lists.
pub const LISTS: &str = "schemas.lists";

/// Beyond, nobody finds their way in the tree.
const MAX_LEVELS: usize = 5;

/// The events of the values of a list, in the order of [`What`]. Made by
/// [`value_events!`](crate::value_events).
pub type ValueEvents = [EventType; 6];

/// The events of a [`ValueList`] that is not a tree, from the name of its values:
/// `value_events!("address_type")`.
#[macro_export]
macro_rules! value_events {
    ($object:literal) => {{
        use crm_kernel::events::{EventType, names};
        [
            EventType::declared(concat!($object, ".added"), names::CREATED, &[]),
            EventType::declared(concat!($object, ".renamed"), names::RENAMED, &[]),
            EventType::declared(concat!($object, ".reordered"), names::REORDERED, &[]),
            EventType::declared(concat!($object, ".archived"), names::WITHDRAWN, &[]),
            EventType::declared(concat!($object, ".restored"), names::PUT_BACK, &[]),
            EventType::declared(concat!($object, ".deleted"), names::DELETED, &[]),
        ]
    }};
}

#[derive(Clone, Copy)]
enum What {
    Added,
    Updated,
    Reordered,
    Archived,
    Restored,
    Deleted,
}

/// A list that comes with a module. Only administrators change it.
pub struct ValueList {
    /// Its key in `schemas.lists`, e.g. `accounts.address_types`.
    pub list: &'static str,
    /// Column of the records that holds the key of a value.
    pub column: &'static str,
    /// What has a value cannot be without one: there is always one to choose.
    pub never_empty: bool,
    /// In the order: added, updated, reordered, archived, restored, deleted.
    pub events: ValueEvents,
    /// Needed to read the list.
    pub read: Permission,
}

/// A value among those that can be chosen.
#[derive(Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct ListValue {
    pub(crate) id: Uuid,
    /// What the records have. Never changes, whatever its name.
    pub(crate) key: String,
    #[sqlx(json)]
    pub(crate) labels: Labels,
    /// The one it is a part of.
    pub(crate) parent_id: Option<Uuid>,
    /// Among those of the same parent.
    position: i32,
    pub(crate) archived_at: Option<DateTime<Utc>>,
}

/// The same for whoever changes the list.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ListValueDetail {
    #[serde(flatten)]
    value: ListValue,
    /// Name of who withdrew it, if a person did and it is known.
    archived_by: Option<String>,
    /// What can be done with it, as programs are told.
    actions: Vec<Told>,
}

/// The records of a table that have a value.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ValueUse {
    /// Full name of the table of the records, as in the structure. Those of a
    /// linked table count for the record that has them, once.
    table: String,
    count: i64,
    /// With those that have a value below it.
    pub(crate) with_parts: i64,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ListValueInput {
    /// Made from its name by default.
    #[ts(optional)]
    pub(crate) key: Option<String>,
    pub(crate) labels: Labels,
    #[ts(optional = nullable)]
    pub(crate) parent_id: Option<Uuid>,
}

/// What may change once it exists: its key may not.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ListValueUpdate {
    pub(crate) labels: Labels,
    #[ts(optional = nullable)]
    pub(crate) parent_id: Option<Uuid>,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ListValueOrder")]
pub struct Order {
    #[ts(optional = nullable)]
    parent_id: Option<Uuid>,
    /// All its active values, in the order wanted.
    values: Vec<Uuid>,
}

/// A list with its values, archived ones included.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ValueList")]
pub struct ListView {
    key: String,
    labels: Labels,
    /// Its values can be parts of others.
    tree: bool,
    /// The tenant made it.
    own: bool,
    /// Key of the module of the tenant that it was made in. The others are those
    /// of the base module.
    module: Option<String>,
    /// Those of a same parent are in order.
    values: Vec<ListValue>,
    /// Those deleted since, for the history.
    former: Vec<FormerValue>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct FormerValue {
    key: String,
    labels: Labels,
}

const KEY: Column = Column {
    key: "key",
    names: Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave"),
};
const LABELS: Column = Column {
    key: "labels",
    names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
};
const POSITION: Column = Column {
    key: "position",
    names: Names::new("Rang", "Position", "Posición", "Position", "Posizione"),
};

/// Not that of the other objects: a value is withdrawn, not archived.
pub const WITHDRAWN_ON: Column = Column {
    key: "archived_at",
    names: Names::new(
        "Retirée le",
        "Withdrawn on",
        "Retirado el",
        "Zurückgezogen am",
        "Ritirato il",
    ),
};

/// What events tell of a value.
const FIELDS: &[Column] = &[KEY, LABELS, POSITION, WITHDRAWN_ON];

/// The same when it can be a part of another.
pub(crate) const OWN_FIELDS: &[Column] = &[
    KEY,
    LABELS,
    Column {
        key: "list",
        names: Names::new(
            "Liste de valeurs",
            "List of values",
            "Lista de valores",
            "Werteliste",
            "Elenco di valori",
        ),
    },
    Column {
        key: "parent_id",
        names: Names::new(
            "Fait partie de",
            "Part of",
            "Forma parte de",
            "Teil von",
            "Fa parte di",
        ),
    },
    POSITION,
    WITHDRAWN_ON,
];

impl ValueList {
    /// What its events are about. `name` starts their names.
    pub const fn object(&'static self, name: &'static str, names: Names) -> ObjectType {
        ObjectType {
            name,
            names,
            table: VALUES,
            list: Some(ListKey::Of(self.list)),
            id: "id",
            title: &["labels"],
            links: &[],
            fields: FIELDS,
            archivable: false,
            parts: &[],
            properties: None,
            events: &self.events,
        }
    }

    pub fn routes(&'static self) -> Router<Db> {
        routes().layer(Extension(self))
    }

    /// The values that go away with a change of the settings. `used` and
    /// `erase` are about the records of the module that have one: a query that
    /// counts them, and what takes it away from them, from the key in SQL.
    pub fn removals(
        &self,
        held: Held,
        used: impl Fn(&str) -> String,
        erase: impl Fn(&str) -> String,
        before: &SettingsState,
        after: &SettingsState,
    ) -> Vec<Removal> {
        let gone = gone(self.list, before, after).into_iter();
        gone.filter_map(|(row, kept)| {
            let key = quoted(row["key"].as_str()?);
            let removal = Removal::new(&row, held)?.used(used(&key));
            let removal = removal.erase(erase(&key));
            Some(match kept {
                Some(rows) => removal.keeping(rows),
                None => removal,
            })
        })
        .collect()
    }

    /// Checks that something can get this value, which cannot go until the end
    /// of the transaction. `current` is the one it has: accepted even archived.
    pub async fn check(&self, tx: &mut TenantTx, key: &str, current: Option<&str>) -> Result<()> {
        // Those who change the list wait.
        sqlx::query("SELECT FROM schemas.lists WHERE key = $1 FOR SHARE")
            .bind(self.list)
            .execute(tx.conn())
            .await?;
        let archived: Option<bool> = sqlx::query_scalar(
            "WITH RECURSIVE path AS (
                 SELECT id, parent_id, archived_at FROM schemas.list_values
                 WHERE list = $1 AND key = $2
                 UNION
                 SELECT v.id, v.parent_id, v.archived_at
                 FROM schemas.list_values v JOIN path p ON v.id = p.parent_id
             ) SELECT bool_or(archived_at IS NOT NULL) FROM path",
        )
        .bind(self.list)
        .bind(key)
        .fetch_one(tx.conn())
        .await?;
        match archived {
            Some(false) => Ok(()),
            Some(true) if current == Some(key) => Ok(()),
            Some(true) => Err(Error::invalid(Reason::ValueArchived).on(self.column)),
            None => Err(Error::invalid(Reason::UnknownValue).on(self.column)),
        }
    }

    /// Place of each value in the list, by key.
    pub async fn positions(&self, tx: &mut TenantTx) -> Result<HashMap<String, i32>> {
        let rows: Vec<(String, i32)> =
            sqlx::query_as("SELECT key, position FROM schemas.list_values WHERE list = $1")
                .bind(self.list)
                .fetch_all(tx.conn())
                .await?;
        Ok(rows.into_iter().collect())
    }
}

/// Keys of the lists where values can be parts of others.
pub async fn trees(tx: &mut TenantTx) -> Result<Vec<String>> {
    Ok(
        sqlx::query_scalar("SELECT key FROM schemas.lists WHERE tree")
            .fetch_all(tx.conn())
            .await?,
    )
}

/// Keys of the values of every list, archived ones included, by list.
pub async fn value_keys(tx: &mut TenantTx) -> Result<HashMap<String, HashSet<String>>> {
    let values: Vec<(String, String)> = sqlx::query_as("SELECT list, key FROM schemas.list_values")
        .fetch_all(tx.conn())
        .await?;
    let mut keys: HashMap<String, HashSet<String>> = HashMap::new();
    for (list, key) in values {
        keys.entry(list).or_default().insert(key);
    }
    Ok(keys)
}

/// A value of a list, for the modules that show them in order.
#[derive(Clone, Debug, sqlx::FromRow)]
pub struct Listed {
    pub key: String,
    #[sqlx(json)]
    pub labels: Labels,
    pub archived: bool,
    /// Key of the value that contains it, in a list with levels.
    pub parent: Option<String>,
}

/// The values of a list, in the order of each level.
pub async fn listed(tx: &mut TenantTx, list: &str) -> Result<Vec<Listed>> {
    Ok(sqlx::query_as(
        "SELECT v.key, v.labels, v.archived_at IS NOT NULL AS archived, p.key AS parent
         FROM schemas.list_values v LEFT JOIN schemas.list_values p ON p.id = v.parent_id
         WHERE v.list = $1 ORDER BY v.position, v.id",
    )
    .bind(list)
    .fetch_all(tx.conn())
    .await?)
}

impl ValueList {
    /// The key of the first value that can be chosen.
    pub async fn first(&self, tx: &mut TenantTx) -> Result<Option<String>> {
        let values = listed(tx, self.list).await?;
        let mut active = values.into_iter().filter(|value| !value.archived);
        Ok(active.next().map(|value| value.key))
    }
}

/// The values of a list among the settings.
fn values_of<'a>(state: &'a SettingsState, list: &str) -> Vec<&'a Value> {
    let values = state.get(VALUES).into_iter().flatten();
    values.filter(|row| row["list"] == list).collect()
}

/// The list with this key, if it goes away: what has it needs it to stay.
pub fn kept(key: &Value, before: &SettingsState, after: &SettingsState) -> Option<Kept> {
    let find = |state: &'_ SettingsState| {
        let mut lists = state.get(LISTS).into_iter().flatten();
        lists.find(|row| row["key"] == *key).cloned()
    };
    let list = find(before).filter(|_| find(after).is_none())?;
    Some(Kept::as_it_was(LISTS, list))
}

/// The values that a list loses with a change of the settings, each one with
/// what it needs to stay, if it can. A new one with the same key takes over from
/// it.
pub fn gone(
    list: &str,
    before: &SettingsState,
    after: &SettingsState,
) -> Vec<(Value, Option<Vec<Kept>>)> {
    let (old, new) = (values_of(before, list), values_of(after, list));
    let has = |rows: &[&Value], column: &str, row: &Value| {
        rows.iter().any(|other| other[column] == row[column])
    };
    let lost = old.iter().filter(|row| !has(&new, "key", row));
    lost.map(|&row| {
        // With those it is a part of, up to one that stays.
        let mut kept = Vec::new();
        let mut free = true;
        let mut next = Some(row);
        while let Some(row) = next.take_if(|_| kept.len() < old.len()) {
            if !has(&new, "id", row) {
                next = old
                    .iter()
                    .copied()
                    .find(|other| other["id"] == row["parent_id"]);
                free &= !has(&new, "key", row);
                kept.push(Kept::archived(VALUES, row.clone()));
            }
        }
        kept.extend(self::kept(&row["list"], before, after));
        (row.clone(), free.then_some(kept))
    })
    .collect()
}

/// The list that a request is about: one of a module, or one of the tenant,
/// whose key is in the address.
pub(crate) struct Asked {
    pub(crate) key: String,
    module: Option<&'static ValueList>,
}

#[derive(Deserialize)]
struct OfList {
    list: String,
}

#[derive(Deserialize)]
struct One {
    id: Uuid,
}

impl<S: Send + Sync> FromRequestParts<S> for Asked {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self> {
        if let Some(&list) = parts.extensions.get::<&'static ValueList>() {
            return Ok(Self {
                key: list.list.to_owned(),
                module: Some(list),
            });
        }
        let Path(OfList { list }) = Path::from_request_parts(parts, state).await?;
        Ok(Self {
            key: list,
            module: None,
        })
    }
}

impl Asked {
    /// One that the tenant made.
    pub fn of_tenant(key: String) -> Self {
        Self { key, module: None }
    }

    async fn begin(&self, db: &Db, ctx: &Context, needed: Permission) -> Result<TenantTx> {
        let mut tx = db.begin(ctx, needed).await?;
        // Those of the modules have their own address, and their own rights.
        let query = "SELECT EXISTS (SELECT FROM schemas.lists
                                    WHERE key = $1 AND (module IS NOT NULL) = $2)";
        let exists: bool = sqlx::query_scalar(query)
            .bind(&self.key)
            .bind(self.module.is_some())
            .fetch_one(tx.conn())
            .await?;
        exists.then_some(tx).ok_or(Error::NotFound)
    }

    async fn read(&self, db: &Db, ctx: &Context) -> Result<TenantTx> {
        let needed = self.module.map_or(Permission::Member, |list| list.read);
        self.begin(db, ctx, needed).await
    }

    /// For a change: nobody else changes the list, nor chooses one of its
    /// values for a record of a module, until the end of the transaction.
    async fn write(&self, db: &Db, ctx: &Context) -> Result<(TenantTx, Tree)> {
        let needed = self.module.map_or(WRITE, |_| Permission::Admin);
        let mut tx = self.begin(db, ctx, needed).await?;
        let tree = self.hold(&mut tx).await?;
        Ok((tx, tree))
    }

    /// The same, in a transaction that has begun.
    pub async fn hold(&self, tx: &mut TenantTx) -> Result<Tree> {
        // It may have been deleted while this was waiting.
        let tree = sqlx::query_scalar("SELECT tree FROM schemas.lists WHERE key = $1 FOR UPDATE")
            .bind(&self.key)
            .fetch_optional(tx.conn())
            .await?
            .ok_or(Error::NotFound)?;
        let values = values(tx, &self.key).await?;
        Ok(Tree { tree, values })
    }

    /// Ends a change, and answers with the list as it became.
    async fn done(&self, mut tx: TenantTx) -> Result<Json<Vec<ListValueDetail>>> {
        let values = details(&mut tx, self).await?;
        tx.commit().await?;
        Ok(Json(values))
    }

    async fn tell(&self, tx: &mut TenantTx, what: What, id: Uuid) -> Result<()> {
        let events = self
            .module
            .map_or(&objects::VALUE_EVENTS, |list| &list.events);
        events::record(tx, events[what as usize], id).await
    }

    /// One more, at the end.
    pub async fn add(&self, tx: &mut TenantTx, tree: &Tree, input: ListValueInput) -> Result<Uuid> {
        let language = culture::reference(tx).await?.language();
        let labels = input.labels.validated("labels", language)?;
        tree.check_parent(input.parent_id, None)?;
        check_labels(tx, &self.key, &labels, input.parent_id, None).await?;
        if let Some(key) = &input.key {
            if !is_key(key) {
                return Err(Error::invalid(Reason::ValueKeyFormat).on("key"));
            }
            if let Some(value) = tree.values.iter().find(|value| value.key == *key) {
                let reason = match value.archived_at {
                    Some(_) => Reason::ValueExists {
                        name: value.labels.get(language).unwrap_or(key).to_owned(),
                        withdrawn: Some(value.id),
                    },
                    None => Reason::KeyTaken { key: key.clone() },
                };
                return Err(Error::conflict(reason).on("key"));
            }
        }
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO schemas.list_values (id, list, key, parent_id, labels, position)
         VALUES ($1, $2, COALESCE($3, schemas.new_key($2, $4)), $5, $6, $7)",
        )
        .bind(id)
        .bind(&self.key)
        .bind(&input.key)
        .bind(labels.get(language))
        .bind(input.parent_id)
        .bind(Jsonb(&labels))
        .bind(tree.end_of(input.parent_id))
        .execute(tx.conn())
        .await?;
        self.tell(tx, What::Added, id).await?;
        Ok(id)
    }

    /// Renames a value, or moves it elsewhere with everything below it.
    pub async fn change(
        &self,
        tx: &mut TenantTx,
        tree: &Tree,
        id: Uuid,
        input: ListValueUpdate,
    ) -> Result<()> {
        let language = culture::reference(tx).await?.language();
        let labels = input.labels.validated("labels", language)?;
        let before = tree.find(id)?;
        let mut position = before.position;
        if input.parent_id != before.parent_id {
            tree.check_parent(input.parent_id, Some(id))?;
            position = tree.end_of(input.parent_id);
        }
        check_labels(tx, &self.key, &labels, input.parent_id, Some(id)).await?;
        sqlx::query(
        "UPDATE schemas.list_values SET parent_id = $2, labels = $3, position = $4 WHERE id = $1",
    )
    .bind(id)
    .bind(input.parent_id)
    .bind(Jsonb(labels))
    .bind(position)
    .execute(tx.conn())
    .await?;
        self.tell(tx, What::Updated, id).await
    }

    /// Puts the active values of a parent in the given order.
    pub async fn put_in_order(
        &self,
        tx: &mut TenantTx,
        tree: &Tree,
        parent_id: Option<Uuid>,
        values: &[Uuid],
    ) -> Result<()> {
        let mut expected: Vec<Uuid> = tree.active(parent_id).map(|value| value.id).collect();
        let mut given = values.to_vec();
        expected.sort();
        given.sort();
        if given != expected {
            return Err(Error::conflict(Common::ListChanged));
        }
        let Some(first) = values.first() else {
            return Ok(());
        };
        sqlx::query(
            "UPDATE schemas.list_values v SET position = o.position::int - 1
             FROM unnest($1::uuid[]) WITH ORDINALITY o (id, position)
             WHERE v.id = o.id AND v.position <> o.position - 1",
        )
        .bind(values)
        .execute(tx.conn())
        .await?;
        self.tell(tx, What::Reordered, *first).await
    }

    /// Withdraws a value, or puts it back. Nothing if it is so already.
    pub async fn set_archived(
        &self,
        tx: &mut TenantTx,
        tree: &Tree,
        id: Uuid,
        archived: bool,
    ) -> Result<()> {
        if tree.find(id)?.archived_at.is_some() == archived {
            return Ok(());
        }
        if archived {
            self.check_not_last(tree, id)?;
        }
        sqlx::query(
            "UPDATE schemas.list_values
             SET archived_at = CASE WHEN $2 THEN now() END,
                 archived_by = CASE WHEN $2 THEN kernel.current_actor() END
             WHERE id = $1",
        )
        .bind(id)
        .bind(archived)
        .execute(tx.conn())
        .await?;
        let what = if archived {
            What::Archived
        } else {
            What::Restored
        };
        self.tell(tx, what, id).await
    }
    fn check_not_last(&self, all: &Tree, id: Uuid) -> Result<()> {
        let mut others = all.values.iter();
        if self.module.is_some_and(|list| list.never_empty)
            && !others.any(|value| value.archived_at.is_none() && value.id != id)
        {
            return Err(Error::conflict(Reason::LastValue));
        }
        Ok(())
    }
}

fn routes() -> Router<Db> {
    Router::new()
        .route("/", get(list).post(add))
        .route("/uses", get(uses))
        .route("/order", put(reorder))
        .route("/{id}", put(update))
        .route("/{id}/archive", post(archive))
        .route("/{id}/restore", post(restore))
}

/// For all the lists, and to change those of the tenant.
pub fn own_routes() -> Router<Db> {
    Router::new()
        .route("/", get(all).post(make))
        .route("/{list}", put(rename).delete(remove))
        .nest("/{list}/values", routes())
}

const COLUMNS: &str = "id, key, labels, parent_id, position, archived_at";

/// Those of a same parent are in order.
async fn values(tx: &mut TenantTx, list: &str) -> Result<Vec<ListValue>> {
    Ok(sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM schemas.list_values WHERE list = $1 ORDER BY position, id"
    )))
    .bind(list)
    .fetch_all(tx.conn())
    .await?)
}

/// The records that have each value of a list, in all the modules, native
/// columns and custom properties alike.
pub(crate) async fn used(tx: &mut TenantTx, list: &str) -> Result<HashMap<Uuid, Vec<ValueUse>>> {
    // Where each table of records is counted, with the column that has the id.
    let records = tx.records().await?;
    let counted: HashMap<&str, (&str, &str)> = (records.iter())
        .flat_map(|record| {
            let object = record.object;
            let parts = object.parts.iter();
            let parts = parts.map(|part| (part.table, (object.table, part.owner)));
            parts.chain([(object.table, (object.table, "id"))])
        })
        .collect();
    let holders: Vec<(String, String, Vec<String>)> =
        sqlx::query_as("SELECT * FROM schemas.held_in($1)")
            .bind(list)
            .fetch_all(tx.conn())
            .await?;
    // These names come from the catalogue of the database, already quoted, and
    // from what the modules tell.
    let held = holders.iter().filter_map(|(table, column, owners)| {
        let Some((root, between)) = owners.split_first() else {
            let (object, id) = counted.get(table.as_str())?;
            return Some(format!("SELECT '{object}', {id}, {column} FROM {table}"));
        };
        let (object, id) = counted.get(root.as_str())?;
        let mut from = format!("{table} t0");
        for (i, table) in between.iter().chain([root]).enumerate() {
            from += &format!(" JOIN {table} t{0} ON t{0}.id = t{i}.parent_id", i + 1);
        }
        let last = owners.len();
        Some(format!(
            "SELECT '{object}', t{last}.{id}, t0.{column} FROM {from}"
        ))
    });
    let told = "SELECT * FROM unnest($2::text[], $3::uuid[], $4::text[])".to_owned();
    let held: Vec<_> = held.chain([told]).collect();
    let mut tables = Vec::new();
    let (mut ids, mut keys) = (Vec::new(), Vec::new());
    for (table, id, key) in reference::uses_of_list(tx, list).await? {
        tables.push(table);
        ids.push(id);
        keys.push(key);
    }
    let counts: Vec<(Uuid, String, i64, i64)> = sqlx::query_as(AssertSqlSafe(format!(
        "WITH RECURSIVE held (object, id, key) AS ({}), above (id, key) AS (
             SELECT id, key FROM schemas.list_values WHERE list = $1
             UNION ALL
             SELECT v.parent_id, a.key
             FROM above a JOIN schemas.list_values v ON v.id = a.id
             WHERE v.parent_id IS NOT NULL
         )
         SELECT v.id, h.object, count(DISTINCT h.id) FILTER (WHERE h.key = v.key),
                count(DISTINCT h.id)
         FROM held h JOIN above USING (key) JOIN schemas.list_values v ON v.id = above.id
         GROUP BY v.id, h.object ORDER BY v.id, count(DISTINCT h.id) DESC, h.object",
        held.join(" UNION ALL ")
    )))
    .bind(list)
    .bind(tables)
    .bind(ids)
    .bind(keys)
    .fetch_all(tx.conn())
    .await?;
    let mut used: HashMap<_, Vec<_>> = HashMap::new();
    for (value, table, count, with_parts) in counts {
        used.entry(value).or_default().push(ValueUse {
            table,
            count,
            with_parts,
        });
    }
    Ok(used)
}

async fn details(tx: &mut TenantTx, asked: &Asked) -> Result<Vec<ListValueDetail>> {
    let list = asked.key.as_str();
    let actors: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT id, archived_by FROM schemas.list_values
         WHERE list = $1 AND archived_at IS NOT NULL AND archived_by IS NOT NULL",
    )
    .bind(list)
    .fetch_all(tx.conn())
    .await?;
    let mut names: HashMap<&str, Option<String>> = HashMap::new();
    for (_, actor) in &actors {
        if !names.contains_key(actor.as_str()) {
            names.insert(actor, actor_name(tx, actor).await?);
        }
    }
    let actors: HashMap<Uuid, &str> = actors.iter().map(|(id, by)| (*id, by.as_str())).collect();
    let locks = Locks::of(tx).await?;
    let all = asked.hold(tx).await?;
    let own = asked.module.is_none();
    let states: Vec<_> = (all.values.iter())
        .map(|value| all.state(value, asked.module))
        .collect();
    let values = all.values.into_iter().zip(states);
    let details = values.map(|(value, state)| ListValueDetail {
        actions: menus::of_value(own, state, &locks),
        archived_by: (actors.get(&value.id)).and_then(|by| names.get(by).cloned().flatten()),
        value,
    });
    Ok(details.collect())
}

/// The values of a list, before a change.
pub(crate) struct Tree {
    /// Its values can be parts of others.
    pub(crate) tree: bool,
    pub(crate) values: Vec<ListValue>,
}

impl Tree {
    /// `module`: for a list of the program.
    pub fn state(&self, value: &ListValue, module: Option<&ValueList>) -> ValueState {
        if value.archived_at.is_some() {
            return ValueState::Withdrawn;
        }
        let above = self.path(value.id);
        if above.iter().any(|one| one.archived_at.is_some()) {
            return ValueState::WithdrawnAbove;
        }
        let mut others = self.values.iter();
        let is_last = module.is_some_and(|list| list.never_empty)
            && !others.any(|one| one.archived_at.is_none() && one.id != value.id);
        if is_last {
            ValueState::Last
        } else {
            ValueState::Offered
        }
    }

    /// Those that are offered, of the same parent.
    pub fn active(&self, parent_id: Option<Uuid>) -> impl Iterator<Item = &ListValue> {
        let all = self.children(parent_id);
        all.filter(|value| value.archived_at.is_none())
    }

    /// Those that are offered, each followed by what it contains.
    pub fn in_order(&self) -> Vec<&ListValue> {
        let mut all = Vec::new();
        let mut waiting: Vec<_> = self.active(None).collect();
        waiting.reverse();
        while let Some(value) = waiting.pop() {
            all.push(value);
            let mut parts: Vec<_> = self.active(Some(value.id)).collect();
            parts.reverse();
            waiting.extend(parts);
        }
        all
    }

    /// How many of those that are offered it contains.
    pub fn below(&self, id: Uuid) -> usize {
        let parts = self.active(Some(id));
        parts.map(|part| 1 + self.below(part.id)).sum()
    }

    pub fn find(&self, id: Uuid) -> Result<&ListValue> {
        let mut values = self.values.iter();
        values.find(|value| value.id == id).ok_or(Error::NotFound)
    }

    fn children(&self, parent_id: Option<Uuid>) -> impl Iterator<Item = &ListValue> {
        let values = self.values.iter();
        values.filter(move |value| value.parent_id == parent_id)
    }

    /// The value, then the one it is a part of, and so on.
    fn path(&self, id: Uuid) -> Vec<&ListValue> {
        let mut path = Vec::new();
        let mut next = Some(id);
        while let Some(value) = next.and_then(|id| self.find(id).ok()) {
            path.push(value);
            next = value.parent_id;
        }
        path
    }

    /// Number of levels from this value down.
    fn height(&self, id: Uuid) -> usize {
        let below = self.children(Some(id));
        1 + below.map(|child| self.height(child.id)).max().unwrap_or(0)
    }

    /// Checks that something can be put under this parent: a new value, or one
    /// with everything below it.
    fn check_parent(&self, parent_id: Option<Uuid>, moved: Option<Uuid>) -> Result<()> {
        let Some(parent_id) = parent_id else {
            return Ok(());
        };
        let refuse = |reason| Err(Error::invalid(reason).on("parent_id"));
        let path = self.path(parent_id);
        if path.is_empty() || !self.tree {
            return refuse(Reason::UnknownValue);
        }
        if path.iter().any(|value| Some(value.id) == moved) {
            return refuse(Reason::ValueInItself);
        }
        if path.iter().any(|value| value.archived_at.is_some()) {
            return refuse(Reason::ValueArchived);
        }
        if path.len() + moved.map_or(1, |id| self.height(id)) > MAX_LEVELS {
            return refuse(Reason::TooManyLevels { max: MAX_LEVELS });
        }
        Ok(())
    }

    /// Where to add something under this parent: at the end.
    fn end_of(&self, parent_id: Option<Uuid>) -> i32 {
        let positions = self.children(parent_id).map(|value| value.position + 1);
        positions.max().unwrap_or(0)
    }
}

/// Within the same parent, one name is one value. "Other" can be in several.
async fn check_labels(
    tx: &mut TenantTx,
    list: &str,
    labels: &Labels,
    parent_id: Option<Uuid>,
    except: Option<Uuid>,
) -> Result<()> {
    // One that is still offered comes first: nothing can be put back instead.
    let taken: Option<(String, String, Option<Uuid>)> = sqlx::query_as(
        "SELECT language, theirs.value, CASE WHEN archived_at IS NOT NULL THEN id END
         FROM schemas.list_values, jsonb_each_text(labels) theirs (language, value)
         JOIN jsonb_each_text($3) ours (language, value) USING (language)
         WHERE id IS DISTINCT FROM $1 AND list = $4 AND parent_id IS NOT DISTINCT FROM $2
             AND schemas.plain_label(theirs.value) = schemas.plain_label(ours.value)
         ORDER BY archived_at IS NOT NULL
         LIMIT 1",
    )
    .bind(except)
    .bind(parent_id)
    .bind(Jsonb(labels))
    .bind(list)
    .fetch_optional(tx.conn())
    .await?;
    match taken {
        None => Ok(()),
        Some((language, name, withdrawn)) => {
            let reason = Reason::ValueExists { name, withdrawn };
            Err(Error::conflict(reason).on(format!("labels.{language}")))
        }
    }
}

/// Every list, of the modules and of the tenant. The forms need their names,
/// and the history those of the values that are gone.
async fn all(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<ListView>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    type Declared = (String, Jsonb<Labels>, bool, bool, Option<String>);
    let lists: Vec<Declared> = sqlx::query_as(
        "SELECT key, labels, tree, module IS NULL, own_module
         FROM schemas.lists
         WHERE own_module IS NULL OR NOT schemas.is_archived('m_' || own_module || '.')
         ORDER BY module, key",
    )
    .fetch_all(tx.conn())
    .await?;
    let mut values: HashMap<String, Vec<ListValue>> = HashMap::new();
    #[derive(sqlx::FromRow)]
    struct Row {
        list: String,
        #[sqlx(flatten)]
        value: ListValue,
    }
    let rows: Vec<Row> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT list, {COLUMNS} FROM schemas.list_values ORDER BY position, id"
    )))
    .fetch_all(tx.conn())
    .await?;
    for Row { list, value } in rows {
        values.entry(list).or_default().push(value);
    }
    let mut former: HashMap<String, Vec<FormerValue>> = HashMap::new();
    let rows: Vec<(String, String, Jsonb<Labels>)> = sqlx::query_as(
        "SELECT DISTINCT ON (h.data ->> 'list', h.data ->> 'key')
                h.data ->> 'list', h.data ->> 'key', h.data -> 'labels'
         FROM schemas.list_values_history h
         WHERE NOT EXISTS (SELECT FROM schemas.list_values v
                           WHERE v.list = h.data ->> 'list' AND v.key = h.data ->> 'key')
         ORDER BY h.data ->> 'list', h.data ->> 'key', h.tracking_id DESC",
    )
    .fetch_all(tx.conn())
    .await?;
    for (list, key, Jsonb(labels)) in rows {
        let value = FormerValue { key, labels };
        former.entry(list).or_default().push(value);
    }
    let lists = lists
        .into_iter()
        .map(|(key, Jsonb(labels), tree, own, module)| ListView {
            values: values.remove(&key).unwrap_or_default(),
            former: former.remove(&key).unwrap_or_default(),
            key,
            labels,
            tree,
            own,
            module,
        });
    Ok(Json(lists.collect()))
}

/// Whether the tenant made this list. Not one that is archived with its module.
pub async fn is_own(tx: &mut TenantTx, list: &str) -> Result<bool> {
    let own = "SELECT EXISTS (SELECT FROM schemas.lists
                              WHERE key = $1 AND module IS NULL
                                  AND (own_module IS NULL
                                       OR NOT schemas.is_archived('m_' || own_module || '.')))";
    Ok(sqlx::query_scalar(own)
        .bind(list)
        .fetch_one(tx.conn())
        .await?)
}

/// Two lists never have the same name, in the same language. `path` is where
/// these ones were given.
async fn check_list_labels(
    tx: &mut TenantTx,
    labels: &Labels,
    except: Option<&str>,
    path: &str,
) -> Result<()> {
    let taken: Option<(String, String)> = sqlx::query_as(
        "SELECT language, theirs.value
         FROM schemas.lists, jsonb_each_text(labels) theirs (language, value)
         JOIN jsonb_each_text($1) ours (language, value) USING (language)
         WHERE key IS DISTINCT FROM $2
             AND schemas.plain_label(theirs.value) = schemas.plain_label(ours.value)
         LIMIT 1",
    )
    .bind(Jsonb(labels))
    .bind(except)
    .fetch_optional(tx.conn())
    .await?;
    match taken {
        None => Ok(()),
        Some((language, name)) => {
            let error = Error::conflict(Reason::ListExists { name });
            Err(error.on(format!("{path}.{language}")))
        }
    }
}

/// A list, and where it goes.
#[derive(Deserialize, TS)]
#[ts(export, rename = "NewValueList")]
struct NewList {
    /// Key of the module of the tenant that has it. Without any, it goes with the
    /// objects of the program.
    #[ts(optional)]
    module: Option<String>,
    list: ListInput,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "MadeList")]
struct Made {
    key: String,
}

/// Makes a list that no property has yet.
async fn make(
    State(db): State<Db>,
    ctx: Context,
    Json(NewList { module, list }): Json<NewList>,
) -> Result<(StatusCode, Json<Made>)> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    store::lock_structure(&mut tx).await?;
    if let Some(module) = &module {
        modules::check_exists(&mut tx, module).await?;
    }
    let key = create(&mut tx, list, module.as_deref()).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(Made { key })))
}

/// Makes a list, in this module of the tenant if it is given. Returns its key.
/// What is refused is told at the names that a list has for the caller.
pub async fn create(tx: &mut TenantTx, input: ListInput, module: Option<&str>) -> Result<String> {
    let language = culture::reference(tx).await?.language();
    let labels = input.labels.validated("labels", language)?;
    check_list_labels(tx, &labels, None, "labels").await?;
    if let Some(key) = &input.key {
        if !is_key(key) {
            return Err(Error::invalid(Reason::ValueKeyFormat).on("key"));
        }
        let taken: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT FROM schemas.lists WHERE key = $1)")
                .bind(key)
                .fetch_one(tx.conn())
                .await?;
        if taken {
            let key = key.clone();
            return Err(Error::conflict(Reason::KeyTaken { key }).on("key"));
        }
    }
    let id = Uuid::now_v7();
    let key = sqlx::query_scalar(
        "INSERT INTO schemas.lists (id, key, labels, tree, own_module)
         VALUES ($1, COALESCE($2, schemas.new_list_key($3)), $4, $5, $6) RETURNING key",
    )
    .bind(id)
    .bind(&input.key)
    .bind(labels.get(language))
    .bind(Jsonb(&labels))
    .bind(input.tree)
    .bind(module)
    .fetch_one(tx.conn())
    .await?;
    events::record(tx, objects::LIST_CREATED, id).await?;
    Ok(key)
}

/// Changes the names of a list of the tenant. Its key stays, and so do the
/// records.
async fn rename(
    State(db): State<Db>,
    ctx: Context,
    list: Asked,
    Json(input): Json<ListUpdate>,
) -> Result<StatusCode> {
    let mut tx = list.begin(&db, &ctx, WRITE).await?;
    // Lists are also made with the properties.
    store::lock_structure(&mut tx).await?;
    rename_to(&mut tx, &list.key, input.labels).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The same for one of the tenant, in a transaction that has begun.
pub(crate) async fn rename_to(tx: &mut TenantTx, list: &str, labels: Labels) -> Result<()> {
    let language = culture::reference(tx).await?.language();
    let labels = labels.validated("labels", language)?;
    let (id, Jsonb(before)): (Uuid, Jsonb<Labels>) =
        sqlx::query_as("SELECT id, labels FROM schemas.lists WHERE key = $1 FOR UPDATE")
            .bind(list)
            .fetch_optional(tx.conn())
            .await?
            .ok_or(Error::NotFound)?;
    // One named before the CRM had the same list can still be translated.
    let changed = labels.changed_from(&before);
    check_list_labels(tx, &changed, Some(list), "labels").await?;
    sqlx::query("UPDATE schemas.lists SET labels = $2 WHERE id = $1")
        .bind(id)
        .bind(Jsonb(labels))
        .execute(tx.conn())
        .await?;
    events::record(tx, objects::LIST_RENAMED, id).await
}

/// The list of a value of the tenant.
pub(crate) async fn list_with(tx: &mut TenantTx, value: Uuid) -> Result<Option<String>> {
    let list = "SELECT v.list FROM schemas.list_values v JOIN schemas.lists l ON l.key = v.list
                WHERE v.id = $1 AND l.module IS NULL";
    Ok(sqlx::query_scalar(list)
        .bind(value)
        .fetch_optional(tx.conn())
        .await?)
}

pub(crate) async fn id_of(tx: &mut TenantTx, list: &str) -> Result<Uuid> {
    let id = sqlx::query_scalar("SELECT id FROM schemas.lists WHERE key = $1")
        .bind(list)
        .fetch_optional(tx.conn())
        .await?;
    id.ok_or(Error::NotFound)
}

/// Every value that it ever had.
pub(crate) async fn rows_of(tx: &mut TenantTx, list: &str) -> Result<Vec<Uuid>> {
    Ok(sqlx::query_scalar(
        "SELECT DISTINCT row_id FROM schemas.list_values_history WHERE data ->> 'list' = $1",
    )
    .bind(list)
    .fetch_all(tx.conn())
    .await?)
}

/// Deletes a list of the tenant with its values, unless a property has it,
/// archived or in a group.
async fn remove(State(db): State<Db>, ctx: Context, list: Asked) -> Result<StatusCode> {
    let mut tx = list.begin(&db, &ctx, WRITE).await?;
    delete(&mut tx, &list.key).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// For one of the tenant. Returns how many values went with it.
pub async fn delete(tx: &mut TenantTx, list: &str) -> Result<usize> {
    // Nobody makes a property with it meanwhile.
    store::lock_structure(tx).await?;
    let id: Uuid = sqlx::query_scalar("SELECT id FROM schemas.lists WHERE key = $1 FOR UPDATE")
        .bind(list)
        .fetch_optional(tx.conn())
        .await?
        .ok_or(Error::NotFound)?;
    let used: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT FROM schemas.fields WHERE list = $1)")
            .bind(list)
            .fetch_one(tx.conn())
            .await?;
    if used {
        return Err(Error::conflict(Reason::ListUsed));
    }
    let used_by = alike::ignoring(tx, list).await?;
    if !used_by.is_empty() {
        return Err(Error::conflict(Common::SettingUsed { used_by }));
    }
    let values: Vec<Uuid> =
        sqlx::query_scalar("DELETE FROM schemas.list_values WHERE list = $1 RETURNING id")
            .bind(list)
            .fetch_all(tx.conn())
            .await?;
    sqlx::query("DELETE FROM schemas.lists WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    let deleted = objects::VALUE_EVENTS[What::Deleted as usize];
    events::record_all(tx, deleted, &values).await?;
    events::record(tx, objects::LIST_DELETED, id).await?;
    Ok(values.len())
}

async fn list(
    State(db): State<Db>,
    ctx: Context,
    list: Asked,
) -> Result<Json<Vec<ListValueDetail>>> {
    let mut tx = list.read(&db, &ctx).await?;
    Ok(Json(details(&mut tx, &list).await?))
}

/// The records that have each value, by id. Those that nothing has are not there.
async fn uses(
    State(db): State<Db>,
    ctx: Context,
    list: Asked,
) -> Result<Json<HashMap<Uuid, Vec<ValueUse>>>> {
    let mut tx = list.read(&db, &ctx).await?;
    Ok(Json(used(&mut tx, &list.key).await?))
}

async fn add(
    State(db): State<Db>,
    ctx: Context,
    list: Asked,
    Json(input): Json<ListValueInput>,
) -> Result<(StatusCode, Json<Vec<ListValueDetail>>)> {
    let (mut tx, tree) = list.write(&db, &ctx).await?;
    list.add(&mut tx, &tree, input).await?;
    Ok((StatusCode::CREATED, list.done(tx).await?))
}

async fn update(
    State(db): State<Db>,
    ctx: Context,
    list: Asked,
    Path(One { id }): Path<One>,
    Json(input): Json<ListValueUpdate>,
) -> Result<Json<Vec<ListValueDetail>>> {
    let (mut tx, tree) = list.write(&db, &ctx).await?;
    list.change(&mut tx, &tree, id, input).await?;
    list.done(tx).await
}

async fn reorder(
    State(db): State<Db>,
    ctx: Context,
    list: Asked,
    Json(Order { parent_id, values }): Json<Order>,
) -> Result<Json<Vec<ListValueDetail>>> {
    let (mut tx, tree) = list.write(&db, &ctx).await?;
    list.put_in_order(&mut tx, &tree, parent_id, &values)
        .await?;
    list.done(tx).await
}

/// Withdraws a value, whether something has it or not.
async fn archive(
    db: State<Db>,
    ctx: Context,
    list: Asked,
    id: Path<One>,
) -> Result<Json<Vec<ListValueDetail>>> {
    set_archived(db, ctx, list, id, true).await
}

/// Puts it back, with what is below it that was not withdrawn by itself.
async fn restore(
    db: State<Db>,
    ctx: Context,
    list: Asked,
    id: Path<One>,
) -> Result<Json<Vec<ListValueDetail>>> {
    set_archived(db, ctx, list, id, false).await
}

async fn set_archived(
    State(db): State<Db>,
    ctx: Context,
    list: Asked,
    Path(One { id }): Path<One>,
    archived: bool,
) -> Result<Json<Vec<ListValueDetail>>> {
    let (mut tx, tree) = list.write(&db, &ctx).await?;
    list.set_archived(&mut tx, &tree, id, archived).await?;
    list.done(tx).await
}
