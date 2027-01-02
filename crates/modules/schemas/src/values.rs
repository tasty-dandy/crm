//! The values of the custom properties: see `structure` for where they are.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use crm_kernel::records::RecordType;
use crm_kernel::{Error, Result, TenantTx, history};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use uuid::Uuid;

use crate::structure::{Holder, Storage, type_of};
use crate::{Definition, Field, Reason, Table, calculated, duplicates, held, links, one, store};

async fn hold(tx: &mut TenantTx, table: &'static str) -> Result<()> {
    sqlx::query(AssertSqlSafe(format!(
        "LOCK TABLE {table} IN ACCESS SHARE MODE"
    )))
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Whether a record has nothing there. What fills in only the empty fields of a record, from a
/// form or from an automation, tells them by this.
pub fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Array(all) => all.is_empty(),
        Value::String(text) => text.trim().is_empty(),
        _ => false,
    }
}

/// The same as [`Table::definition`], for whoever only knows the type of the records.
pub async fn definition_of(tx: &mut TenantTx, record: &RecordType) -> Result<Option<Definition>> {
    let Some(properties) = &record.object.properties else {
        return Ok(None);
    };
    hold(tx, record.object.table).await?;
    store::for_target(tx, properties.target).await
}

/// Values of the active properties of a record, by property key, for whoever only knows
/// its type. None for one that is not there.
pub async fn values_of(
    tx: &mut TenantTx,
    record: &RecordType,
    id: Uuid,
) -> Result<Map<String, Value>> {
    let definition = definition_of(tx, record).await?;
    let mut all = read_rows(tx, record.object.table, &[id], definition.as_ref()).await?;
    Ok(all.remove(&id).unwrap_or_default())
}

/// The same, with what the masked ones have in full, by key. For what the CRM does by itself:
/// whoever gives one of them out says so first, with [`crate::note_shown`].
pub async fn values_with_masked(
    tx: &mut TenantTx,
    record: &RecordType,
    id: Uuid,
) -> Result<(Map<String, Value>, HashMap<String, (Field, Value)>)> {
    let definition = definition_of(tx, record).await?;
    let mut all = whole_rows(tx, record.object.table, &[id], definition.as_ref()).await?;
    let whole = all.remove(&id).unwrap_or_default();
    let fields = definition.iter().flat_map(Definition::active_fields);
    let masked = fields.filter(|field| field.masked).filter_map(|field| {
        let value = whole.get(&field.key)?.clone();
        Some((field.key.clone(), (field.clone(), value)))
    });
    let masked = masked.collect();
    Ok((told(definition.as_ref(), whole), masked))
}

/// What is told of values that someone has just typed: see [`crm_kernel::masks`].
pub fn told(definition: Option<&Definition>, mut values: Map<String, Value>) -> Map<String, Value> {
    if let Some(definition) = definition {
        definition.hide(&mut values);
    }
    values
}

/// Masked values are only told in part.
async fn read_rows(
    tx: &mut TenantTx,
    table: &str,
    ids: &[Uuid],
    definition: Option<&Definition>,
) -> Result<HashMap<Uuid, Map<String, Value>>> {
    let mut rows = whole_rows(tx, table, ids, definition).await?;
    if let Some(definition) = definition {
        rows.values_mut().for_each(|values| definition.hide(values));
    }
    Ok(rows)
}

/// The same with the whole values, for who writes down that they were given.
pub(crate) async fn whole_rows(
    tx: &mut TenantTx,
    table: &str,
    ids: &[Uuid],
    definition: Option<&Definition>,
) -> Result<HashMap<Uuid, Map<String, Value>>> {
    let columns: Vec<String> = named(definition)
        .map(|(field, name)| match Storage::of(field) {
            Storage::Column => format!("t.\"{name}\" AS \"{}\"", field.key),
            _ => format!("i.data -> '{name}' AS \"{}\"", field.key),
        })
        .collect();
    if columns.is_empty() || ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows: Vec<(Uuid, Json<Map<String, Value>>)> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT t.id, (SELECT to_jsonb(r) FROM (SELECT {}) r)
         FROM {name} t, LATERAL (SELECT {name}_inner(t.id) AS data) i WHERE t.id = ANY ($1)",
        columns.join(", "),
        name = table
    )))
    .bind(ids)
    .fetch_all(tx.conn())
    .await?;
    let filled = |(id, Json(mut values)): (Uuid, Json<Map<String, Value>>)| {
        values.retain(|_, value| !value.is_null());
        (id, values)
    };
    Ok(rows.into_iter().map(filled).collect())
}

// The name of a `Table` only comes from literals in the code. Keys and columns
// of the fields are made of [a-z0-9_]: see `FieldInput::validated`.
impl Table {
    /// The properties of these records, if the tenant defined some. None of
    /// their columns goes away until the end of the transaction.
    pub async fn definition(&self, tx: &mut TenantTx) -> Result<Option<Definition>> {
        self.hold(tx).await?;
        store::for_target(tx, self.target).await
    }

    /// None of its columns goes away until the end of the transaction.
    pub(crate) async fn hold(&self, tx: &mut TenantTx) -> Result<()> {
        hold(tx, self.name).await
    }

    /// Values of the active properties of a record, by property key.
    pub async fn read(
        &self,
        tx: &mut TenantTx,
        id: Uuid,
        definition: Option<&Definition>,
    ) -> Result<Map<String, Value>> {
        let mut all = self.read_all(tx, &[id], definition).await?;
        match (definition, all.remove(&id)) {
            (_, Some(values)) => Ok(values),
            (Some(_), None) if named(definition).next().is_some() => Err(Error::NotFound),
            _ => Ok(Map::new()),
        }
    }

    /// The same for several records, by id.
    pub async fn read_all(
        &self,
        tx: &mut TenantTx,
        ids: &[Uuid],
        definition: Option<&Definition>,
    ) -> Result<HashMap<Uuid, Map<String, Value>>> {
        read_rows(tx, self.name, ids, definition).await
    }

    /// The first ids, as many as `most`, of the rows that have all these values, archived or
    /// not: of this record, for a linked table. Each value is under the key of an active
    /// property with a single value, or of a text or a link that the table has of its own,
    /// as [`Definition::key_value`] gives it. If only records that were merged have them, those
    /// that stand for these.
    pub async fn with_values(
        &self,
        tx: &mut TenantTx,
        definition: Option<&Definition>,
        owner: Option<Uuid>,
        values: &[(String, String)],
        most: i64,
    ) -> Result<Vec<Uuid>> {
        let mut conditions = Vec::new();
        for (rank, (key, _)) in values.iter().enumerate() {
            let own = self.columns.iter().find(|column| column.key == key);
            let (column, kind) = match own {
                Some(column) if column.key.ends_with("_id") => (column.key, "uuid"),
                Some(column) => (column.key, "text"),
                None => {
                    let mut named = named(definition);
                    let found = named.find(|(field, _)| field.key == *key);
                    let Some((field, column)) = found else {
                        return Err(Error::invalid(Reason::UnknownProperty).on(key));
                    };
                    (column, type_of(field))
                }
            };
            conditions.push(format!("\"{column}\" = ($2::text[])[{}]::{kind}", rank + 1));
        }
        if let Some(owner) = &self.owner {
            conditions.push(format!("\"{}\" = $1", owner.key));
        }
        let values: Vec<&str> = values.iter().map(|(_, value)| value.as_str()).collect();
        let found = format!(
            "SELECT id FROM {} WHERE ($1::uuid IS NULL OR true) AND {}",
            self.name,
            conditions.join(" AND ")
        );
        let found = match self.owner {
            Some(_) => found,
            None => format!(
                "WITH found AS (
                     SELECT f.id, m.record_id IS NOT NULL AS merged
                     FROM ({found}) f LEFT JOIN kernel.merged m ON m.record_id = f.id
                 )
                 SELECT DISTINCT kernel.kept(id) AS id FROM found
                 WHERE merged = (SELECT bool_and(merged) FROM found)"
            ),
        };
        Ok(
            sqlx::query_scalar(AssertSqlSafe(format!("{found} ORDER BY id LIMIT $3")))
                .bind(owner)
                .bind(values)
                .bind(most)
                .fetch_all(tx.conn())
                .await?,
        )
    }

    /// The same at a past time, with the properties of that time.
    pub async fn read_at(
        &self,
        tx: &mut TenantTx,
        id: Uuid,
        at: DateTime<Utc>,
    ) -> Result<Map<String, Value>> {
        let keys = store::active_columns_at(tx, self.target, at).await?;
        let row: Option<Map<String, Value>> = history::row_at(tx, self.name, id, at).await?;
        Ok(row.map_or_else(Map::new, |row| told_at(&row, &keys)))
    }

    /// The rows of a linked table that a record had at a past time, sorted by
    /// id, each with its values.
    pub async fn rows_at<T: DeserializeOwned>(
        &self,
        tx: &mut TenantTx,
        record: Uuid,
        at: DateTime<Utc>,
    ) -> Result<Vec<(T, Map<String, Value>)>> {
        let Some(owner) = &self.owner else {
            return Err(Error::Internal(format!("{} has no owner", self.name)));
        };
        let keys = store::active_columns_at(tx, self.target, at).await?;
        let rows: Vec<Map<String, Value>> =
            history::children_at(tx, self.name, owner.key, record, at).await?;
        rows.into_iter()
            .map(|row| {
                let values = told_at(&row, &keys);
                Ok((serde_json::from_value(row.into())?, values))
            })
            .collect()
    }

    /// Writes the values that differ from the current ones, and only those.
    /// Values of archived properties are left untouched, so that restoring a
    /// property brings them back.
    pub(crate) async fn put(
        &self,
        tx: &mut TenantTx,
        id: Uuid,
        definition: Option<&Definition>,
        extended: &Map<String, Value>,
        current: &Map<String, Value>,
    ) -> Result<()> {
        if let Some(definition) = definition {
            links::check_values(tx, definition, extended, current).await?;
            let record = one::make_way(tx, self, id, definition, extended, current).await?;
            self.write(tx, id, definition, extended, current).await?;
            if let Some(record) = record {
                one::settle(tx, self, definition, record).await?;
            }
            held::save(tx, self, id, definition, extended, current).await?;
            if definition.every_field().any(Field::is_calculated) {
                calculated::settle(tx, self.target, &[id]).await?;
            }
        }
        // Its own columns are written first, and count too.
        duplicates::refuse(tx, self.object, Some(self.target), id).await
    }

    /// The same for what comes with a module: whoever takes it back may not see
    /// what it leads to.
    pub(crate) async fn write(
        &self,
        tx: &mut TenantTx,
        id: Uuid,
        definition: &Definition,
        extended: &Map<String, Value>,
        current: &Map<String, Value>,
    ) -> Result<()> {
        let record = Holder::new(self, definition.schema.id);
        let mut inner = Writing::default();
        let mut columns = Vec::new();
        for (field, name) in named(Some(definition)) {
            if extended.get(&field.key) == current.get(&field.key) {
                continue;
            }
            match Storage::of(field) {
                Storage::Column => {
                    columns.push(format!("\"{name}\" = {}", typed(field, "$2::jsonb")));
                }
                _ => {
                    let parents = "SELECT $1::uuid AS parent_id, $2::jsonb AS item";
                    inner.add(&record, field, definition, parents);
                }
            }
        }
        if columns.is_empty() && inner.0.is_empty() {
            return Ok(());
        }
        // All at once: the history has a single change.
        let parts = if inner.0.is_empty() {
            String::new()
        } else {
            format!("WITH {} ", inner.0.join(", "))
        };
        let last = if columns.is_empty() {
            "SELECT $1::uuid, $2::jsonb".to_owned()
        } else {
            format!(
                "UPDATE {} SET {} WHERE id = $1",
                self.name,
                columns.join(", ")
            )
        };
        sqlx::query(AssertSqlSafe(parts + &last))
            .bind(id)
            .bind(Json(extended))
            .execute(tx.conn())
            .await
            // Someone has just deleted a value of a list.
            .map_err(|error| match error.as_database_error() {
                Some(cause) if cause.is_foreign_key_violation() => {
                    Error::invalid(Reason::UnknownValue).on("extended")
                }
                _ => error.into(),
            })?;
        Ok(())
    }
}

/// The values of the row of this table with this name, as [`Table::read`] gives
/// them, in SQL. The masked ones are left out: what comes with a module has none. So are those that
/// are worked out.
pub(crate) fn current(table: &Table, definition: Option<&Definition>, row: &str) -> String {
    let columns: Vec<String> = open(definition)
        .map(|(field, name)| match Storage::of(field) {
            Storage::Column => format!("{row}.\"{name}\" AS \"{}\"", field.key),
            _ => format!(
                "{}_inner({row}.id) -> '{name}' AS \"{}\"",
                table.name, field.key
            ),
        })
        .collect();
    if columns.is_empty() {
        return "'{}'::jsonb".to_owned();
    }
    format!(
        "(SELECT jsonb_strip_nulls(to_jsonb(c)) FROM (SELECT {}) c)",
        columns.join(", ")
    )
}

/// The statement that gives many records their name and all their values at
/// once: those of the rows of `from`, by the columns `id`, `name` and
/// `extended`. It has `is_new` for those that were just made. The rows of a linked table
/// only have values: `from` tells their record. The masked ones stay as they are, and so do
/// those that are worked out.
pub(crate) fn write_all(table: &Table, definition: Option<&Definition>, from: &str) -> String {
    let mut inner = Writing::default();
    let mut columns = match &table.owner {
        Some(owner) => vec![format!("{0} = d.{0}", owner.key)],
        None => vec![
            "name = d.name".to_owned(),
            "version = r.version + CASE WHEN d.is_new THEN 0 ELSE 1 END".to_owned(),
            "updated_at = now()".to_owned(),
        ],
    };
    if let Some(definition) = definition {
        let record = Holder::new(table, definition.schema.id);
        for (field, name) in open(Some(definition)) {
            if Storage::of(field) == Storage::Column {
                columns.push(format!("\"{name}\" = {}", typed(field, "d.extended")));
            } else {
                let parents = format!("SELECT id AS parent_id, extended AS item FROM {from}");
                inner.add(&record, field, definition, &parents);
            }
        }
    }
    let parts = match inner.0.is_empty() {
        true => String::new(),
        false => format!("WITH {}\n", inner.0.join(",\n")),
    };
    format!(
        "{parts}UPDATE {} r SET {}\nFROM {from} d WHERE r.id = d.id;",
        table.name,
        columns.join(", ")
    )
}

/// The values in a past row, by property key. `keys` are those of the columns.
fn told_at(row: &Map<String, Value>, keys: &HashMap<String, String>) -> Map<String, Value> {
    let values = keys
        .iter()
        .filter_map(|(column, key)| Some((key.clone(), row.get(column)?.clone())));
    values.filter(|(_, value)| !value.is_null()).collect()
}

/// The active properties, with the name of their column or of their table.
pub(crate) fn named(definition: Option<&Definition>) -> impl Iterator<Item = (&Field, &str)> {
    definition
        .into_iter()
        .flat_map(Definition::active_fields)
        .filter_map(|field| Some((field, field.column_name.as_deref()?)))
}

/// Those that are told whole, and that someone typed.
fn open(definition: Option<&Definition>) -> impl Iterator<Item = (&Field, &str)> {
    named(definition).filter(|(field, _)| !field.masked && !field.is_calculated())
}

/// Takes the value of a property from the JSON object `from`, NULL without one.
fn typed(field: &Field, from: &str) -> String {
    format!("({from} ->> '{}')::{}", field.key, type_of(field))
}

/// The parts of a query that writes values in inner tables, each one named to
/// be read by others.
#[derive(Default)]
struct Writing(Vec<String>);

impl Writing {
    /// Makes the rows of a property those that the JSON object `item` asks for.
    /// `parents` are the rows that have it: a query for `parent_id` and `item`.
    fn add(&mut self, holder: &Holder, field: &Field, definition: &Definition, parents: &str) {
        let Some(inner) = holder.table(field) else {
            return;
        };
        let (table, key, n) = (inner.name(), &field.key, self.0.len());
        let group = Storage::of(field) == Storage::Group;
        // What there is to be, then what goes and what stays.
        let items = match (group, field.multiple) {
            (true, false) => format!(
                "SELECT parent_id, 1 AS position, item -> '{key}' AS item
                 FROM parents WHERE item -> '{key}' IS NOT NULL"
            ),
            (true, true) => format!(
                "SELECT parent_id, rank::int AS position, one AS item
                 FROM parents, jsonb_array_elements(parents.item -> '{key}')
                     WITH ORDINALITY items (one, rank)"
            ),
            (false, _) => format!(
                "SELECT parent_id, rank::int AS position, one::{} AS value
                 FROM parents, jsonb_array_elements_text(parents.item -> '{key}')
                     WITH ORDINALITY items (one, rank)",
                type_of(field)
            ),
        };
        self.0.push(format!(
            "wanted{n} AS (WITH parents AS ({parents}) {items})"
        ));
        self.0.push(format!(
            "gone{n} AS (
                 DELETE FROM {table} t USING ({parents}) p WHERE t.parent_id = p.parent_id
                     AND NOT EXISTS (SELECT FROM wanted{n} w
                                     WHERE (w.parent_id, w.position) = (t.parent_id, t.position)))"
        ));
        if !group {
            self.0.push(format!(
                "kept{n} AS (
                     INSERT INTO {table} AS t (parent_id, position, value)
                     SELECT parent_id, position, value FROM wanted{n}
                     ON CONFLICT (parent_id, position) DO UPDATE SET value = excluded.value
                         WHERE t.value IS DISTINCT FROM excluded.value)"
            ));
            return;
        }
        let nested = definition.nested(field);
        let (columns, others): (Vec<_>, Vec<_>) = nested
            .iter()
            .partition(|field| Storage::of(field) == Storage::Column);
        let mut names = vec!["parent_id".to_owned(), "position".to_owned()];
        let mut values = names.clone();
        for field in columns {
            names.extend(inner.column(field).map(|column| format!("\"{column}\"")));
            values.push(typed(field, "item"));
        }
        let set: Vec<_> = names[1..]
            .iter()
            .map(|name| format!("{name} = excluded.{name}"))
            .collect();
        self.0.push(format!(
            "kept{n} AS (
                 INSERT INTO {table} ({}) SELECT {} FROM wanted{n}
                 ON CONFLICT (parent_id, position) DO UPDATE SET {}
                 RETURNING id, parent_id, position)",
            names.join(", "),
            values.join(", "),
            set.join(", ")
        ));
        // A row that goes takes what it has with it.
        let parents = format!(
            "SELECT k.id AS parent_id, w.item
             FROM kept{n} k JOIN wanted{n} w USING (parent_id, position)"
        );
        for field in others {
            self.add(&inner, field, definition, &parents);
        }
    }
}

/// Checks the values sent for a record: see [`Definition::validate`].
pub fn validate(
    definition: Option<&Definition>,
    values: &Map<String, Value>,
    current: &Map<String, Value>,
) -> Result<Map<String, Value>> {
    match definition {
        Some(definition) => definition.validate(values, current),
        None if values.is_empty() => Ok(Map::new()),
        None => Err(Error::invalid(Reason::NoCustomProperties).on("extended")),
    }
}
