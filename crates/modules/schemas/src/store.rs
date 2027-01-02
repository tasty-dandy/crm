use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use crm_kernel::culture::{self, Labels};
use crm_kernel::text::required;
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{Error, Reason as Common, Result, TenantTx, auth, events, history};
use futures_util::TryStreamExt;
use serde::Deserialize;
use serde_json::Value;
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use uuid::Uuid;

use crate::model::{
    Field, FieldInput, FieldType, FieldUpdate, ListInput, Schema, SchemaInput, check_calculated,
    check_choice, check_file, check_format, check_link_guards, check_masked, check_norm,
    check_visible, file_rules, visible_characters,
};
use crate::named::People;
use crate::one::{self, One};
use crate::rules::{self, Budget, Norm, Rule, When};
use crate::structure::{self, Place, Properties};
use crate::{
    Definition, Reason, Table, approvals, business, calculated, duplicates, links, lists, modules,
    named, norms, numbers, objects, reach, reference, searchable, sources,
};

/// The schema extending a type of record, if the tenant defined one.
pub async fn for_target(tx: &mut TenantTx, target: &str) -> Result<Option<Definition>> {
    match id_for_target(tx, target).await? {
        Some(id) => load(tx, id).await,
        None => Ok(None),
    }
}

pub async fn id_for_target(tx: &mut TenantTx, target: &str) -> Result<Option<Uuid>> {
    Ok(
        sqlx::query_scalar("SELECT id FROM schemas.schemas WHERE target = $1")
            .bind(target)
            .fetch_optional(tx.conn())
            .await?,
    )
}

/// Returns the schema extending a table, creating it if needed.
pub async fn ensure(tx: &mut TenantTx, table: &Table) -> Result<Schema> {
    let language = culture::reference(tx).await?.language();
    ensure_for(tx, table.target, table.names.get(language)).await
}

/// The same for any target, with the name of the schema.
pub async fn ensure_for(tx: &mut TenantTx, target: &str, name: &str) -> Result<Schema> {
    let created: Option<Schema> = sqlx::query_as(
        "INSERT INTO schemas.schemas (id, target, name) VALUES ($1, $2, $3)
         ON CONFLICT (target) DO NOTHING
         RETURNING id, target, name, created_at, archived_at",
    )
    .bind(Uuid::now_v7())
    .bind(target)
    .bind(name)
    .fetch_optional(tx.conn())
    .await?;
    if let Some(schema) = created {
        events::record(tx, objects::SCHEMA_CREATED, schema.id).await?;
        return Ok(schema);
    }
    Ok(
        sqlx::query_as("SELECT * FROM schemas.schemas WHERE target = $1")
            .bind(target)
            .fetch_one(tx.conn())
            .await?,
    )
}

/// Keys of the properties that were active at the given time, by column.
pub async fn active_columns_at(
    tx: &mut TenantTx,
    target: &str,
    at: DateTime<Utc>,
) -> Result<HashMap<String, String>> {
    #[derive(Deserialize)]
    struct PastField {
        key: String,
        column_name: Option<String>,
        archived_at: Option<DateTime<Utc>>,
    }
    let Some(schema_id) = id_for_target(tx, target).await? else {
        return Ok(HashMap::new());
    };
    let fields: Vec<PastField> =
        history::children_at(tx, "schemas.fields", "schema_id", schema_id, at).await?;
    Ok(fields
        .into_iter()
        .filter(|field| field.archived_at.is_none())
        .filter_map(|field| Some((field.column_name?, field.key)))
        .collect())
}

/// Loads a schema and everything nested in it.
async fn load(tx: &mut TenantTx, id: Uuid) -> Result<Option<Definition>> {
    let Some(schema) = find(tx, id).await? else {
        return Ok(None);
    };
    let fields = sqlx::query_as(
        "WITH RECURSIVE reachable AS (
             SELECT $1::uuid AS id
             UNION
             SELECT f.nested_schema_id FROM schemas.fields f JOIN reachable r ON f.schema_id = r.id
             WHERE f.nested_schema_id IS NOT NULL
         )
         SELECT f.* FROM schemas.fields f JOIN reachable r ON f.schema_id = r.id
         ORDER BY f.position, f.id",
    )
    .bind(id)
    .fetch_all(tx.conn())
    .await?;
    let mut definition = Definition::new(schema, fields);
    let lists = definition.lists();
    if !lists.is_empty() {
        // A value is withdrawn with the one it is a part of.
        let values: Vec<(String, String, bool)> = sqlx::query_as(
            "WITH RECURSIVE tree AS (
                 SELECT id, list, key, archived_at IS NOT NULL AS archived
                 FROM schemas.list_values WHERE list = ANY ($1) AND parent_id IS NULL
                 UNION ALL
                 SELECT v.id, v.list, v.key, t.archived OR v.archived_at IS NOT NULL
                 FROM schemas.list_values v JOIN tree t ON v.parent_id = t.id
             ) SELECT list, key, archived FROM tree",
        )
        .bind(lists)
        .fetch_all(tx.conn())
        .await?;
        definition.set_values(values);
    }
    let norms = definition.norms();
    if !norms.is_empty() {
        definition.set_norms(norms::find(tx, &norms).await?);
    }
    Ok(Some(definition))
}

async fn find(tx: &mut TenantTx, id: Uuid) -> Result<Option<Schema>> {
    Ok(
        sqlx::query_as("SELECT * FROM schemas.schemas WHERE id = $1")
            .bind(id)
            .fetch_optional(tx.conn())
            .await?,
    )
}

pub async fn get(tx: &mut TenantTx, id: Uuid) -> Result<Schema> {
    find(tx, id).await?.ok_or(Error::NotFound)
}

/// All the fields of a schema, archived ones included.
pub async fn fields(tx: &mut TenantTx, schema_id: Uuid) -> Result<Vec<Field>> {
    Ok(
        sqlx::query_as("SELECT * FROM schemas.fields WHERE schema_id = $1 ORDER BY position, id")
            .bind(schema_id)
            .fetch_all(tx.conn())
            .await?,
    )
}

/// The fields of every schema, sorted for display.
pub async fn all_fields(tx: &mut TenantTx) -> Result<Vec<Field>> {
    Ok(
        sqlx::query_as("SELECT * FROM schemas.fields ORDER BY position, id")
            .fetch_all(tx.conn())
            .await?,
    )
}

/// The properties of each type of record, by target, archived ones included.
/// Those of the groups are not told.
pub async fn fields_by_target(tx: &mut TenantTx) -> Result<HashMap<String, Vec<Field>>> {
    let targets: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT id, target FROM schemas.schemas WHERE target IS NOT NULL")
            .fetch_all(tx.conn())
            .await?;
    let targets: HashMap<_, _> = targets.into_iter().collect();
    let mut fields: HashMap<String, Vec<Field>> = HashMap::new();
    for field in all_fields(tx).await? {
        if let Some(target) = targets.get(&field.schema_id) {
            fields.entry(target.clone()).or_default().push(field);
        }
    }
    Ok(fields)
}

/// Puts the active fields in the given order. Archived ones keep their place.
pub async fn reorder_fields(
    tx: &mut TenantTx,
    schema_id: Uuid,
    order: &[Uuid],
) -> Result<Vec<Field>> {
    get(tx, schema_id).await?;
    let mut expected: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM schemas.fields WHERE schema_id = $1 AND archived_at IS NULL FOR UPDATE",
    )
    .bind(schema_id)
    .fetch_all(tx.conn())
    .await?;
    let mut given = order.to_vec();
    expected.sort();
    given.sort();
    if given != expected {
        return Err(Error::conflict(Common::ListChanged));
    }
    let moved = sqlx::query(
        "UPDATE schemas.fields f SET position = o.position::int - 1
         FROM unnest($2::uuid[]) WITH ORDINALITY o (id, position)
         WHERE f.id = o.id AND f.schema_id = $1 AND f.position <> o.position - 1",
    )
    .bind(schema_id)
    .bind(order)
    .execute(tx.conn())
    .await?
    .rows_affected();
    if moved > 0 {
        events::record(tx, objects::FIELDS_REORDERED, schema_id).await?;
    }
    fields(tx, schema_id).await
}

pub async fn list(tx: &mut TenantTx, archived: bool) -> Result<Vec<Schema>> {
    Ok(sqlx::query_as(
        "SELECT * FROM schemas.schemas WHERE (archived_at IS NOT NULL) = $1
         ORDER BY lower(name), id",
    )
    .bind(archived)
    .fetch_all(tx.conn())
    .await?)
}

pub async fn create(tx: &mut TenantTx, input: SchemaInput) -> Result<Schema> {
    let schema: Schema =
        sqlx::query_as("INSERT INTO schemas.schemas (id, name) VALUES ($1, $2) RETURNING *")
            .bind(Uuid::now_v7())
            .bind(required("name", input.name)?)
            .fetch_one(tx.conn())
            .await?;
    events::record(tx, objects::SCHEMA_CREATED, schema.id).await?;
    Ok(schema)
}

pub async fn rename(tx: &mut TenantTx, id: Uuid, input: SchemaInput) -> Result<Schema> {
    let schema: Schema =
        sqlx::query_as("UPDATE schemas.schemas SET name = $2 WHERE id = $1 RETURNING *")
            .bind(id)
            .bind(required("name", input.name)?)
            .fetch_optional(tx.conn())
            .await?
            .ok_or(Error::NotFound)?;
    events::record(tx, objects::SCHEMA_UPDATED, id).await?;
    Ok(schema)
}

/// Gives the schema of a table its name, if there is one with another.
pub async fn name_again(tx: &mut TenantTx, target: &str, name: &str) -> Result<()> {
    let Some(id) = id_for_target(tx, target).await? else {
        return Ok(());
    };
    if get(tx, id).await?.name == name {
        return Ok(());
    }
    let name = name.to_owned();
    rename(tx, id, SchemaInput { name }).await?;
    Ok(())
}

/// Archives or restores a schema. Does nothing if already in that state.
pub async fn set_archived(tx: &mut TenantTx, id: Uuid, archived: bool) -> Result<Schema> {
    if archived && get(tx, id).await?.target.is_some() {
        return Err(Error::conflict(Reason::TableSchema));
    }
    let changed: Option<Schema> = sqlx::query_as(
        "UPDATE schemas.schemas SET archived_at = CASE WHEN $2 THEN now() END
         WHERE id = $1 AND (archived_at IS NOT NULL) <> $2 RETURNING *",
    )
    .bind(id)
    .bind(archived)
    .fetch_optional(tx.conn())
    .await?;
    let Some(schema) = changed else {
        return get(tx, id).await;
    };
    let kind = if archived {
        objects::SCHEMA_ARCHIVED
    } else {
        objects::SCHEMA_RESTORED
    };
    events::record(tx, kind, id).await?;
    Ok(schema)
}

/// A file is in a field of a record, or of one of its lines.
fn check_place(table: Option<&Table>, field_type: FieldType) -> Result<()> {
    if field_type == FieldType::File && table.is_none() {
        return Err(Error::invalid(Reason::FileNotHere).on("type"));
    }
    Ok(())
}

pub async fn add_field(
    tx: &mut TenantTx,
    tables: &[&Table],
    schema_id: Uuid,
    input: FieldInput,
) -> Result<Field> {
    let language = culture::reference(tx).await?.language();
    let mut input = input.validated(language)?;
    let before = start_change(tx).await?;
    let table = lock(tx, tables, schema_id).await?;
    let own = target_of(tx, schema_id).await?;
    business::check_kind(own.as_deref(), input.field_type)?;
    check_place(table, input.field_type)?;
    let about_people =
        table.is_some_and(|table| table.people) || business::is_event(own.as_deref());
    check_labels(tx, table, schema_id, &input.labels, None).await?;
    let own_target = own.clone().filter(|_| table.is_some());
    if let Some(own) = own.filter(|_| input.required && !input.confirmed) {
        business::check_filled(tx, &own, None).await?;
    }
    if let Some(nested_id) = input.nested_schema_id {
        check_nesting(tx, schema_id, nested_id).await?;
    } else if input.field_type == FieldType::Object {
        let name = input.labels.get(language).unwrap_or(&input.key).to_owned();
        input.nested_schema_id = Some(create(tx, SchemaInput { name }).await?.id);
    }
    input.list = choose_list(tx, &before, schema_id, input.list, input.new_list).await?;
    if let Some(target) = &input.target {
        links::check_field(tables, table, target)?;
        links::check_guards(tx, target, &input.guard, &input.search_guard).await?;
    }
    norms::check(tx, input.norm.as_deref()).await?;
    let searchable = input.searchable.unwrap_or_default();
    searchable::check(searchable, input.field_type, own_target.as_deref())?;
    let mask = Mask {
        masked: input.masked.unwrap_or_default(),
        visible: input.visible_characters.unwrap_or(visible_characters()),
        seen_by: input.seen_by.take().unwrap_or_default(),
    };
    let mask = mask.checked(tx, own_target.as_deref()).await?;
    let approval = Approval {
        needed: input.needs_approval.unwrap_or_default(),
        approvers: input.approvers.take().unwrap_or_default(),
    };
    let approval = approval
        .checked(tx, own_target.as_deref(), input.field_type)
        .await?;
    let people = People {
        among: input.among_team,
        opens: input.opens_record.unwrap_or_default(),
    };
    let people = people.checked(tx, input.target.as_deref()).await?;
    let tells_history = input.tells_history.unwrap_or_default();
    sources::check(table, input.target.as_deref(), tells_history)?;
    let one = One {
        only: input.only_one.unwrap_or_default(),
        always: input.always_one.unwrap_or_default(),
    };
    one.check(tx, table, input.field_type, input.multiple)
        .await?;
    let numbering = match input.numbered.unwrap_or(input.numbering.is_some()) {
        false => None,
        true => {
            let (table, target) = table
                .zip(own_target.as_deref())
                .filter(|(_, target)| !business::is_event(Some(target)))
                .ok_or_else(|| Error::invalid(Reason::NumberNotHere).on("numbering"))?;
            numbers::check_fits(
                input.field_type,
                input.format,
                &[
                    (input.multiple, "multiple"),
                    (input.required, "required"),
                    (approval.needed, "needs_approval"),
                    (mask.masked, "masked"),
                    (input.norm.is_some(), "norm"),
                    (!input.formula.is_empty(), "formula"),
                ],
            )?;
            let asked = input.numbering.take().unwrap_or_default();
            let name = table.one.get(language);
            let key = (None, input.key.as_str());
            Some(numbers::checked(tx, (target, name), key, None, asked).await?)
        }
    };
    let column_name = match table {
        Some(_) => Some(new_column(tx, &input.key).await?),
        None => None,
    };
    let (accepts, max_size) = file_rules(input.field_type, input.accepts, input.max_size);
    let field: Field = sqlx::query_as(
        "INSERT INTO schemas.fields
             (id, schema_id, key, labels, type, multiple, required, list, nested_schema_id,
              column_name, norm, minimum, maximum, target, guard, search_guard,
              format, personal, masked, visible_characters, seen_by, needs_approval, approvers,
              among_team, opens_record, accepts, max_size, only_one, always_one, formula,
              tells_history, searchable, numbering, position)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $11, $12, $13, $14, $15, $16, $17, $18, $19,
             $20, $21, $22, $23, $24, $25, $26, $27, $28, $29, $30,
             $31, $32, $33, $34,
             COALESCE($10,
             (SELECT LEAST(max(position)::bigint + 1, 2147483647)::int
              FROM schemas.fields WHERE schema_id = $2), 0))
         ON CONFLICT (schema_id, key) DO NOTHING RETURNING *",
    )
    .bind(Uuid::now_v7())
    .bind(schema_id)
    .bind(&input.key)
    .bind(Json(input.labels))
    .bind(input.field_type)
    .bind(input.multiple)
    .bind(input.required)
    .bind(input.list)
    .bind(input.nested_schema_id)
    .bind(input.position)
    .bind(&column_name)
    .bind(&input.norm)
    .bind(&input.minimum)
    .bind(&input.maximum)
    .bind(&input.target)
    .bind(&input.guard)
    .bind(&input.search_guard)
    .bind(input.format)
    .bind(input.personal.unwrap_or(about_people))
    .bind(mask.masked)
    .bind(mask.visible)
    .bind(&mask.seen_by)
    .bind(approval.needed)
    .bind(&approval.approvers)
    .bind(people.among)
    .bind(people.opens)
    .bind(accepts)
    .bind(max_size)
    .bind(one.only)
    .bind(one.always)
    .bind((!input.formula.is_empty()).then_some(Json(&input.formula)))
    .bind(tells_history)
    .bind(searchable)
    .bind(numbering.as_ref().map(Json))
    .fetch_optional(tx.conn())
    .await?
    .ok_or_else(|| Error::conflict(Reason::KeyTaken { key: input.key }).on("key"))?;
    restructure(tx, tables, &before).await?;
    modules::check_reach(tx).await?;
    let field = check_formula(tx, own_target.as_deref(), field).await?;
    events::record(tx, objects::FIELD_ADDED, schema_id).await?;
    Ok(field)
}

/// Refuses a formula that does not hold. What it gives is as personal as what it reads.
/// `target`: the table that has the field right in it, if one does.
async fn check_formula(tx: &mut TenantTx, target: Option<&str>, field: Field) -> Result<Field> {
    if !field.is_calculated() {
        return Ok(field);
    }
    let Some(target) = target.filter(|target| !business::is_event(Some(target))) else {
        return Err(Error::invalid(Reason::FormulaNotHere).on("formula"));
    };
    let personal = calculated::check_field(tx, target, &field).await?;
    if personal != field.personal {
        sqlx::query("UPDATE schemas.fields SET personal = $2 WHERE id = $1")
            .bind(field.id)
            .bind(personal)
            .execute(tx.conn())
            .await?;
    }
    Ok(Field { personal, ..field })
}

/// What is told of the values of a field.
struct Mask {
    masked: bool,
    visible: i32,
    seen_by: Vec<Uuid>,
}

impl Mask {
    /// `target`: the table that has the field right in it, if one does.
    async fn checked(mut self, tx: &mut TenantTx, target: Option<&str>) -> Result<Self> {
        check_visible(self.visible)?;
        if self.masked && target.is_none_or(|target| business::is_event(Some(target))) {
            return Err(Error::invalid(Reason::NotMaskable).on("masked"));
        }
        self.seen_by.sort_unstable();
        self.seen_by.dedup();
        // None goes away before the field is saved.
        uses::lock(tx).await?;
        let known = auth::check_roles(tx, &self.seen_by).await;
        known.map_err(|error| error.on("seen_by"))?;
        Ok(self)
    }
}

/// Whether someone else accepts what changes in a field, and who can.
struct Approval {
    needed: bool,
    approvers: Vec<Uuid>,
}

impl Approval {
    /// As [`Mask::checked`].
    async fn checked(
        mut self,
        tx: &mut TenantTx,
        target: Option<&str>,
        field_type: FieldType,
    ) -> Result<Self> {
        let on_record = target.is_some_and(|target| !business::is_event(Some(target)));
        if self.needed && (!on_record || field_type == FieldType::Object) {
            return Err(Error::invalid(Reason::NotApprovable).on("needs_approval"));
        }
        self.approvers.sort_unstable();
        self.approvers.dedup();
        uses::lock(tx).await?;
        let known = auth::check_roles(tx, &self.approvers).await;
        known.map_err(|error| error.on("approvers"))?;
        Ok(self)
    }
}

/// The fields that this role can see whole, or whose changes it can accept. For a team,
/// those whose people it gives.
pub async fn relying_on(tx: &mut TenantTx, setting: &Setting<'_>) -> Result<Vec<Usage>> {
    let Some(role) = setting
        .key
        .parse::<Uuid>()
        .ok()
        .filter(|_| [auth::ROLE, auth::TEAM].contains(&setting.kind))
    else {
        return Ok(Vec::new());
    };
    let fields: Vec<(Uuid, Json<Labels>)> = sqlx::query_as(
        "SELECT id, labels FROM schemas.fields WHERE (masked AND $1 = ANY (seen_by))
             OR (needs_approval AND $1 = ANY (approvers)) OR among_team = $1 ORDER BY id",
    )
    .bind(role)
    .fetch_all(tx.conn())
    .await?;
    let usage = |(id, Json(labels))| Usage {
        object: links::FIELD,
        id,
        labels,
    };
    let mut uses: Vec<_> = fields.into_iter().map(usage).collect();
    if setting.kind == auth::ROLE {
        uses.extend(business::with_role(tx, role).await?);
    }
    Ok(uses)
}

/// The key of the list that a field is to have, made now if it is a new one.
async fn choose_list(
    tx: &mut TenantTx,
    before: &Properties,
    schema_id: Uuid,
    list: Option<String>,
    new_list: Option<ListInput>,
) -> Result<Option<String>> {
    if let Some(new_list) = new_list {
        // In the module that has the field, if there is only one.
        let modules = reach::modules(before).remove(&schema_id);
        let module = match Vec::from_iter(modules.into_iter().flatten())[..] {
            [module] if module != reach::BASE => Some(module),
            _ => None,
        };
        let made = lists::create(tx, new_list, module).await;
        return Ok(Some(made.map_err(|error| error.within("new_list"))?));
    }
    if let Some(list) = &list {
        check_list(tx, list).await?;
    }
    Ok(list)
}

/// A name for the column or the table of a property, that no other ever had:
/// the history still holds the values of those deleted. The prefix keeps it
/// apart from the columns of the modules, present and to come.
async fn new_column(tx: &mut TenantTx, key: &str) -> Result<String> {
    Ok(sqlx::query_scalar(
        // At most 63 bytes, all of them ASCII. One more than those of the history: one is free.
        "SELECT candidate FROM (
             SELECT i, 'x_' || left($1, 54) || CASE WHEN i > 1 THEN '_' || i ELSE '' END
                 AS candidate
             FROM generate_series(1, 1 + (SELECT count(*) FROM schemas.fields_history)) i
         ) candidates
         WHERE NOT EXISTS (SELECT FROM schemas.fields_history
                           WHERE data ->> 'column_name' = candidate)
         ORDER BY i LIMIT 1",
    )
    .bind(key)
    .fetch_one(tx.conn())
    .await?)
}

/// Every property as it is, once the other changes of their structure are over:
/// each one looks at all the properties. Two additions could also form a loop
/// together.
pub async fn start_change(tx: &mut TenantTx) -> Result<Properties> {
    lock_structure(tx).await?;
    properties(tx).await
}

/// Until the end of the transaction, nobody else changes the properties, nor
/// makes, renames or deletes a list.
pub async fn lock_structure(tx: &mut TenantTx) -> Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('schemas.structure', 0))")
        .execute(tx.conn())
        .await?;
    Ok(())
}

pub async fn properties(tx: &mut TenantTx) -> Result<Properties> {
    Ok(Properties {
        schemas: sqlx::query_as("SELECT * FROM schemas.schemas")
            .fetch_all(tx.conn())
            .await?,
        fields: all_fields(tx).await?,
    })
}

/// Has the tables follow the properties, that were so before, once nobody is
/// using the records. Everybody else waits behind, so it gives up quickly.
async fn restructure(tx: &mut TenantTx, tables: &[&Table], before: &Properties) -> Result<()> {
    let after = properties(tx).await?;
    let changes = structure::changes(tables, before, &after);
    if changes.is_empty() {
        return Ok(());
    }
    run(tx, &changes).await
}

/// Changes the tables themselves.
pub async fn run(tx: &mut TenantTx, changes: &[String]) -> Result<()> {
    wait_shortly(tx).await?;
    drop_reports(tx).await?;
    // Nobody changes a record here: their values only go from one place to another.
    let moving = async |tx: &mut TenantTx, what: &str| {
        sqlx::query("SELECT set_config('app.settings_version', $1, true)")
            .bind(what)
            .execute(tx.conn())
            .await
    };
    moving(tx, "properties").await?;
    // Names only come from the code, or are in [a-z0-9_].
    sqlx::raw_sql(AssertSqlSafe(changes.join("\n")))
        .execute(tx.conn())
        .await
        .map_err(|error| match code(&error).as_deref() {
            Some("54011") => Error::conflict(Reason::TooManyProperties),
            _ => busy(error),
        })?;
    moving(tx, "").await?;
    Ok(())
}

/// From now on, nobody can store anything in the records of this table.
async fn lock_records(tx: &mut TenantTx, table: &Table) -> Result<()> {
    wait_shortly(tx).await?;
    drop_reports(tx).await?;
    sqlx::query(AssertSqlSafe(format!(
        "LOCK TABLE {} IN ACCESS EXCLUSIVE MODE",
        table.name
    )))
    .execute(tx.conn())
    .await
    .map_err(busy)?;
    Ok(())
}

/// The views for reports read the tables: see `kernel.drop_reports`. They are made again when
/// this is saved.
async fn drop_reports(tx: &mut TenantTx) -> Result<()> {
    sqlx::query("SELECT kernel.drop_reports()")
        .execute(tx.conn())
        .await
        .map_err(busy)?;
    Ok(())
}

async fn wait_shortly(tx: &mut TenantTx) -> Result<()> {
    sqlx::query("SET LOCAL lock_timeout = '3s'")
        .execute(tx.conn())
        .await?;
    Ok(())
}

fn code(error: &sqlx::Error) -> Option<String> {
    Some(error.as_database_error()?.code()?.into_owned())
}

pub fn busy(error: sqlx::Error) -> Error {
    match code(&error).as_deref() {
        Some("55P03") => Error::conflict(Reason::TableBusy),
        _ => error.into(),
    }
}

/// Makes the other changes of a schema wait. Returns the table it extends.
async fn lock<'a>(
    tx: &mut TenantTx,
    tables: &[&'a Table],
    schema_id: Uuid,
) -> Result<Option<&'a Table>> {
    let target: Option<String> =
        sqlx::query_scalar("SELECT target FROM schemas.schemas WHERE id = $1 FOR UPDATE")
            .bind(schema_id)
            .fetch_optional(tx.conn())
            .await?
            .ok_or(Error::NotFound)?;
    let mut tables = tables.iter().copied();
    Ok(tables.find(|table| Some(table.target) == target.as_deref()))
}

pub async fn target_of(tx: &mut TenantTx, schema: Uuid) -> Result<Option<String>> {
    Ok(get(tx, schema).await?.target)
}

/// Refuses a name already borne, in the same language, by the table itself or by another property,
/// even archived.
async fn check_labels(
    tx: &mut TenantTx,
    table: Option<&Table>,
    schema_id: Uuid,
    labels: &Labels,
    except: Option<Uuid>,
) -> Result<()> {
    let columns: Vec<_> = table
        .into_iter()
        .flat_map(|table| table.columns.iter().chain(&table.owner))
        .collect();
    let taken: Option<(String, String)> = sqlx::query_as(
        "SELECT language, theirs.value
         FROM jsonb_array_elements($1) c, jsonb_each_text(c -> 'names') theirs (language, value)
         JOIN jsonb_each_text($2) ours (language, value) USING (language)
         WHERE schemas.plain_label(theirs.value) = schemas.plain_label(ours.value) LIMIT 1",
    )
    .bind(Json(columns))
    .bind(Json(labels))
    .fetch_optional(tx.conn())
    .await?;
    if let (Some((language, name)), Some(table)) = (taken, table) {
        let table = table.target;
        return Err(
            Error::conflict(Reason::ColumnExists { name, table }).on(format!("labels.{language}"))
        );
    }
    let taken: Option<(String, String, bool)> = sqlx::query_as(
        "SELECT language, theirs.value, archived_at IS NOT NULL
         FROM schemas.fields, jsonb_each_text(labels) theirs (language, value)
         JOIN jsonb_each_text($3) ours (language, value) USING (language)
         WHERE schema_id = $1 AND id IS DISTINCT FROM $2
             AND schemas.plain_label(theirs.value) = schemas.plain_label(ours.value)
         ORDER BY archived_at NULLS FIRST LIMIT 1",
    )
    .bind(schema_id)
    .bind(except)
    .bind(Json(labels))
    .fetch_optional(tx.conn())
    .await?;
    match taken {
        None => Ok(()),
        Some((language, name, archived)) => {
            let reason = Reason::PropertyExists { name, archived };
            Err(Error::conflict(reason).on(format!("labels.{language}")))
        }
    }
}

/// A schema cannot contain itself, even through others.
async fn check_nesting(tx: &mut TenantTx, schema_id: Uuid, nested_id: Uuid) -> Result<()> {
    let nested = load(tx, nested_id)
        .await?
        .filter(|nested| nested.schema.archived_at.is_none())
        .ok_or_else(|| Error::invalid(Reason::UnknownSchema).on("nested_schema_id"))?;
    if nested_id == schema_id || nested.contains(schema_id) {
        return Err(Error::invalid(Reason::SchemaInItself).on("nested_schema_id"));
    }
    Ok(())
}

async fn check_list(tx: &mut TenantTx, key: &str) -> Result<()> {
    let known: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT FROM schemas.lists WHERE key = $1)")
            .bind(key)
            .fetch_one(tx.conn())
            .await?;
    if !known {
        return Err(Error::invalid(Reason::ListMismatch).on("list"));
    }
    Ok(())
}

/// Fields with a value in at least one record, among all of them or only one.
pub async fn used_fields(
    tx: &mut TenantTx,
    tables: &[&Table],
    only: Option<Uuid>,
) -> Result<Vec<Uuid>> {
    let properties = properties(tx).await?;
    let ids = properties.fields.iter().map(|field| field.id);
    let mut checks = Vec::new();
    for id in ids.filter(|id| only.is_none_or(|only| only == *id)) {
        for place in tables.iter().flat_map(|table| properties.places(table, id)) {
            let (table, filled) = (place.table(), place.filled("t"));
            checks.push(format!(
                "SELECT '{id}'::uuid WHERE EXISTS (SELECT FROM {table} t WHERE {filled})"
            ));
        }
    }
    if checks.is_empty() {
        return Ok(Vec::new());
    }
    // Names only come from the code, or are in [a-z0-9_].
    Ok(sqlx::query_scalar(AssertSqlSafe(checks.join(" UNION ")))
        .fetch_all(tx.conn())
        .await?)
}

/// Number of records with a value for each field of a table.
pub async fn counts(tx: &mut TenantTx, table: &Table) -> Result<HashMap<Uuid, i64>> {
    let properties = properties(tx).await?;
    let Some(schema) = id_for_target(tx, table.target).await? else {
        return Ok(HashMap::new());
    };
    let fields = properties.fields.iter();
    let places: Vec<(Uuid, Place)> = fields
        .filter(|field| field.schema_id == schema)
        .flat_map(|field| {
            let places = properties.places(table, field.id).into_iter();
            places.map(|place| (field.id, place))
        })
        .collect();
    if places.is_empty() {
        return Ok(HashMap::new());
    }
    let counted: Vec<_> = places
        .iter()
        .map(|(_, place)| {
            let filled = place.filled("t");
            if place.is_column() {
                format!("count(*) FILTER (WHERE {filled})")
            } else {
                format!("(SELECT count(DISTINCT parent_id) FROM {})", place.table())
            }
        })
        .collect();
    // Names only come from the code, or are in [a-z0-9_]. HAVING gives a single
    // row even if none of these is about the columns.
    let numbers: Vec<i64> = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT ARRAY[{}] FROM {} t HAVING true",
        counted.join(", "),
        table.name
    )))
    .fetch_one(tx.conn())
    .await?;
    Ok(places.into_iter().map(|(id, _)| id).zip(numbers).collect())
}

/// Given to the norms to look at the values of all the records.
const MAX_TIME: Duration = Duration::from_secs(2);
/// Beyond, the other requests have their turn.
const TURN: Duration = Duration::from_millis(10);

/// The objects with a value that does not respect what this field asks, in one
/// of these tables: they had it before. None if the field asks nothing, or is
/// elsewhere. Also tells if there may be others, for want of time.
pub async fn off_rule(
    tx: &mut TenantTx,
    tables: &[&Table],
    field: Uuid,
    archived: bool,
) -> Result<(HashSet<Uuid>, bool)> {
    off_norm(tx, tables, field, archived, None).await
}

/// The same with another norm than that of the field, if there is one.
pub async fn off_norm(
    tx: &mut TenantTx,
    tables: &[&Table],
    field: Uuid,
    archived: bool,
    instead: Option<&Norm>,
) -> Result<(HashSet<Uuid>, bool)> {
    let mut found = HashSet::new();
    for table in tables {
        table.hold(tx).await?;
    }
    let properties = properties(tx).await?;
    let mut fields = properties.fields.iter();
    let Some(field) = fields.find(|other| other.id == field) else {
        return Ok((found, false));
    };
    let norms = match &field.norm {
        Some(norm) if instead.is_none() => norms::find(tx, std::slice::from_ref(norm)).await?,
        _ => Vec::new(),
    };
    let Some(rule) = Rule::of(field, instead.or(norms.first())) else {
        return Ok((found, false));
    };
    let mut budget = Budget::new(MAX_TIME);
    let mut turn = Instant::now();
    for table in tables {
        let Some(query) = properties.values(table, field.id) else {
            continue;
        };
        // Names only come from the code, or are in [a-z0-9_].
        let mut values = sqlx::query_as::<_, (Uuid, Value)>(AssertSqlSafe(query))
            .bind(archived)
            .fetch(tx.conn());
        while let Some((id, value)) = values.try_next().await? {
            if found.contains(&id) {
                continue;
            }
            if budget.is_spent() {
                return Ok((found, true));
            }
            if rule.check(&value, When::Before, &mut budget).is_err() {
                found.insert(id);
            }
            if turn.elapsed() > TURN {
                tokio::task::yield_now().await;
                turn = Instant::now();
            }
        }
    }
    Ok((found, false))
}

/// Deletes a field that no record uses, with the structure made for it.
pub async fn delete_field(
    tx: &mut TenantTx,
    tables: &[&Table],
    schema_id: Uuid,
    id: Uuid,
) -> Result<()> {
    let before = start_change(tx).await?;
    lock(tx, tables, schema_id).await?;
    let target = target_of(tx, schema_id).await?;
    for table in tables {
        if !before.places(table, id).is_empty() {
            lock_records(tx, table).await?;
        }
    }
    let field: Field =
        sqlx::query_as("SELECT * FROM schemas.fields WHERE id = $1 AND schema_id = $2 FOR UPDATE")
            .bind(id)
            .bind(schema_id)
            .fetch_optional(tx.conn())
            .await?
            .ok_or(Error::NotFound)?;
    if let Some(target) = target {
        let property = Setting {
            kind: "schema.field",
            within: &target,
            key: &field.key,
        };
        uses::check_none(tx, property).await?;
    }
    let referred = reference::uses_of_field(tx, id).await?.any > 0;
    if referred || !used_fields(tx, tables, Some(id)).await?.is_empty() {
        return Err(Error::conflict(Reason::PropertyUsed));
    }
    sqlx::query("DELETE FROM schemas.fields WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    restructure(tx, tables, &before).await?;
    events::record(tx, objects::FIELD_DELETED, schema_id).await?;
    let mut left: Vec<Uuid> = field.nested_schema_id.into_iter().collect();
    while let Some(nested) = left.pop() {
        let shared: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM schemas.fields WHERE nested_schema_id = $1)",
        )
        .bind(nested)
        .fetch_one(tx.conn())
        .await?;
        if shared {
            continue;
        }
        let inner: Vec<Option<Uuid>> = sqlx::query_scalar(
            "DELETE FROM schemas.fields WHERE schema_id = $1 RETURNING nested_schema_id",
        )
        .bind(nested)
        .fetch_all(tx.conn())
        .await?;
        left.extend(inner.into_iter().flatten());
        sqlx::query("DELETE FROM schemas.schemas WHERE id = $1")
            .bind(nested)
            .execute(tx.conn())
            .await?;
        events::record(tx, objects::SCHEMA_DELETED, nested).await?;
    }
    Ok(())
}

/// Another type for a field, or another list or object.
struct Kind {
    field_type: FieldType,
    list: Option<String>,
    target: Option<String>,
}

impl Kind {
    /// `None` if the field stays as it is.
    fn asked(input: &FieldUpdate, before: &Field) -> Result<Option<Self>> {
        let given = [&input.list, &input.target].iter().any(|one| one.is_some());
        if input.field_type.is_none() && !given && input.new_list.is_none() {
            return Ok(None);
        }
        let field_type = input.field_type.unwrap_or(before.field_type);
        let lists = [input.list.is_some(), input.new_list.is_some()];
        check_choice(field_type, lists, input.target.is_some())?;
        let same = (field_type, &input.list, &input.target)
            == (before.field_type, &before.list, &before.target);
        if same {
            return Ok(None);
        }
        if [field_type, before.field_type].contains(&FieldType::Object) {
            return Err(Error::invalid(Reason::GroupStays).on("type"));
        }
        Ok(Some(Self {
            field_type,
            list: input.list.clone(),
            target: input.target.clone(),
        }))
    }
}

/// What a field becomes with another type. Refused while anything has a value for
/// it, or relies on it: a guard compares texts, and not dates.
async fn change_kind(
    tx: &mut TenantTx,
    tables: &[&Table],
    properties: &Properties,
    before: &Field,
    kind: Kind,
    new_list: Option<ListInput>,
) -> Result<Field> {
    let table = lock(tx, tables, before.schema_id).await?;
    for table in tables {
        if !properties.places(table, before.id).is_empty() {
            lock_records(tx, table).await?;
        }
    }
    if let Some(target) = target_of(tx, before.schema_id).await? {
        let property = Setting {
            kind: "schema.field",
            within: &target,
            key: &before.key,
        };
        uses::check_none(tx, property).await?;
    }
    let referred = reference::uses_of_field(tx, before.id).await?.any > 0;
    if referred || !used_fields(tx, tables, Some(before.id)).await?.is_empty() {
        return Err(Error::conflict(Reason::TypeInUse).on("type"));
    }
    check_place(table, kind.field_type)?;
    if let Some(target) = &kind.target {
        links::check_field(tables, table, target)?;
    }
    let list = choose_list(tx, properties, before.schema_id, kind.list, new_list).await?;
    let column_name = match table {
        Some(_) => Some(new_column(tx, &before.key).await?),
        None => None,
    };
    Ok(Field {
        field_type: kind.field_type,
        list,
        target: kind.target,
        column_name,
        ..before.clone()
    })
}

pub async fn update_field(
    tx: &mut TenantTx,
    tables: &[&Table],
    schema_id: Uuid,
    id: Uuid,
    input: FieldUpdate,
) -> Result<Field> {
    let language = culture::reference(tx).await?.language();
    let properties = start_change(tx).await?;
    let mut fields = properties.fields.iter();
    let before = fields
        .find(|field| field.id == id && field.schema_id == schema_id)
        .ok_or(Error::NotFound)?;
    let kind = Kind::asked(&input, before)?;
    let labels = input.labels.validated("labels", language)?;
    let field_type = kind
        .as_ref()
        .map_or(before.field_type, |kind| kind.field_type);
    let (norm, mut minimum, mut maximum) = (input.norm, input.minimum, input.maximum);
    let format = match field_type == before.field_type {
        true => input.format.or(before.format),
        false => input.format.or(field_type.formats().first().copied()),
    };
    check_format(field_type, format)?;
    check_norm(field_type, format, &norm)?;
    norms::check(tx, norm.as_deref()).await?;
    rules::clean_limits(field_type, &mut minimum, &mut maximum)?;
    // A day to come when it was set may be over: the rest can still be changed.
    if (&minimum, &maximum) != (&before.minimum, &before.maximum) {
        rules::check_order(&minimum, &maximum)?;
    }
    // One named before the table had the same column can still be changed.
    let changed = labels.changed_from(&before.labels);
    if changed != Labels::default() {
        let table = lock(tx, tables, schema_id).await?;
        check_labels(tx, table, schema_id, &changed, Some(id)).await?;
    }
    let formula = match input.formula {
        Some(formula) => Some(formula).filter(|formula| !formula.is_empty()),
        None => before.formula.clone(),
    };
    if formula.is_some() {
        check_calculated(
            field_type,
            [
                (input.multiple, "multiple"),
                (input.required, "required"),
                (
                    input.needs_approval.unwrap_or(before.needs_approval),
                    "needs_approval",
                ),
                (input.only_one.unwrap_or(before.only_one), "only_one"),
                (norm.is_some(), "norm"),
                (minimum.is_some(), "minimum"),
                (maximum.is_some(), "maximum"),
            ],
        )?;
    }
    let now = match kind {
        Some(kind) => change_kind(tx, tables, &properties, before, kind, input.new_list).await?,
        None => before.clone(),
    };
    if input.required
        && !before.required
        && !input.confirmed
        && let Some(target) = target_of(tx, schema_id).await?
    {
        business::check_filled(tx, &target, Some(&before.key)).await?;
    }
    let usual = before.masked && field_type == before.field_type;
    let mask = Mask {
        masked: input.masked.unwrap_or(usual),
        visible: input
            .visible_characters
            .unwrap_or(before.visible_characters),
        seen_by: input.seen_by.unwrap_or_else(|| before.seen_by.clone()),
    };
    check_masked(mask.masked, field_type, format, input.multiple)?;
    let target = target_of(tx, schema_id).await?;
    let target = target.filter(|_| before.column_name.is_some());
    let mask = mask.checked(tx, target.as_deref()).await?;
    if mask.masked && !before.masked && reference::uses_of_field(tx, id).await?.any > 0 {
        return Err(Error::conflict(Reason::MaskedInReference).on("masked"));
    }
    // Another type leaves it, unless it is asked for.
    let searchable =
        (input.searchable).unwrap_or(before.searchable && searchable::can_be(field_type));
    searchable::check(searchable, field_type, target.as_deref())?;
    let approval = Approval {
        needed: input.needs_approval.unwrap_or(before.needs_approval),
        approvers: input.approvers.unwrap_or_else(|| before.approvers.clone()),
    };
    let approval = approval.checked(tx, target.as_deref(), field_type).await?;
    if before.needs_approval && !approval.needed {
        // While it still has its former type and its column.
        approvals::settle_field(tx, tables, before, input.waiting_changes).await?;
    }
    let same = now.target == before.target;
    let people = People {
        among: input.among_team,
        opens: input.opens_record.unwrap_or(before.opens_record && same),
    };
    let people = people.checked(tx, now.target.as_deref()).await?;
    let tells_history = input.tells_history.unwrap_or(before.tells_history && same);
    if people.opens && !before.opens_record && same && !input.confirmed {
        let count = named::count(tx, tables, before).await?;
        if count > 0 {
            return Err(Error::conflict(Reason::OpensRecords { count }).on("opens_record"));
        }
    }
    let yes_or_no = field_type == FieldType::Boolean;
    let only = input.only_one.unwrap_or(before.only_one && yes_or_no);
    let one = One {
        only,
        always: input.always_one.unwrap_or(before.always_one && only),
    };
    let table = target.as_deref();
    let table = table.and_then(|target| tables.iter().copied().find(|t| t.target == target));
    one.check(tx, table, field_type, input.multiple).await?;
    sources::check(table, now.target.as_deref(), tells_history)?;
    if one.only && !before.only_one && field_type == before.field_type && !input.confirmed {
        let count = one::several(tx, table, before).await?;
        if count > 0 {
            return Err(Error::conflict(Reason::SeveralTicked { count }).on("only_one"));
        }
    }
    if let Some(target) = target.as_deref()
        && formula.is_some()
        && !before.is_calculated()
        && !input.confirmed
    {
        let after = Field {
            formula: formula.clone(),
            ..now.clone()
        };
        calculated::check_field(tx, target, &after).await?;
        let count = calculated::replaced(tx, target, &after).await?;
        if count > 0 {
            return Err(Error::conflict(Reason::ValuesReplaced { count }).on("formula"));
        }
    }
    let is_numbered = before.is_numbered() && field_type == before.field_type;
    let numbering = match input
        .numbered
        .unwrap_or(input.numbering.is_some() || is_numbered)
    {
        false => {
            numbers::check_free(tx, before).await?;
            None
        }
        true => {
            let (table, target) = table
                .zip(target.as_deref())
                .filter(|(_, target)| !business::is_event(Some(target)))
                .ok_or_else(|| Error::invalid(Reason::NumberNotHere).on("numbering"))?;
            numbers::check_fits(
                field_type,
                format,
                &[
                    (input.multiple, "multiple"),
                    (input.required, "required"),
                    (approval.needed, "needs_approval"),
                    (mask.masked, "masked"),
                    (norm.is_some(), "norm"),
                    (formula.is_some(), "formula"),
                ],
            )?;
            let asked = input.numbering.unwrap_or_default();
            let (name, key) = (table.one.get(language), (Some(id), before.key.as_str()));
            let was = before.numbering.as_ref();
            let now = numbers::checked(tx, (target, name), key, was, asked).await?;
            if !before.is_numbered() && field_type == before.field_type {
                // Nobody gives the same one twice meanwhile.
                lock_records(tx, table).await?;
                if let Some(duplicates) = numbers::twice(tx, table, before).await? {
                    return Err(
                        Error::conflict(Reason::DuplicatesExist { duplicates }).on("numbering")
                    );
                }
            }
            if !before.is_numbered() && !input.confirmed {
                let count = numbers::without(tx, table.name, before).await?;
                if count > 0 {
                    return Err(Error::conflict(Reason::RecordsNumbered { count }).on("numbering"));
                }
            }
            Some(now)
        }
    };
    check_link_guards(field_type, &input.guard, &input.search_guard)?;
    if let Some(target) = &now.target {
        links::check_guards(tx, target, &input.guard, &input.search_guard).await?;
    }
    check_file(field_type, input.accepts, input.max_size)?;
    let (accepts, max_size) = file_rules(
        field_type,
        input.accepts.or(before.accepts),
        input.max_size.or(before.max_size),
    );
    let field: Field = sqlx::query_as(
        "UPDATE schemas.fields
         SET labels = $2, required = $3, position = $4, multiple = $5,
             norm = $6, minimum = $7, maximum = $8,
             type = $9, list = $10, target = $11, column_name = $12,
             guard = $13, search_guard = $14, format = $15, personal = $16,
             masked = $17, visible_characters = $18, seen_by = $19,
             needs_approval = $20, approvers = $21, among_team = $22, opens_record = $23,
             accepts = $24, max_size = $25, only_one = $26, always_one = $27,
             formula = $28, tells_history = $29, searchable = $30,
             numbering = $31
         WHERE id = $1 RETURNING *",
    )
    .bind(id)
    .bind(Json(labels))
    .bind(input.required)
    .bind(input.position)
    .bind(input.multiple)
    .bind(norm)
    .bind(minimum)
    .bind(maximum)
    .bind(now.field_type)
    .bind(&now.list)
    .bind(&now.target)
    .bind(&now.column_name)
    .bind(&input.guard)
    .bind(&input.search_guard)
    .bind(format)
    .bind(input.personal.unwrap_or(before.personal))
    .bind(mask.masked)
    .bind(mask.visible)
    .bind(&mask.seen_by)
    .bind(approval.needed)
    .bind(&approval.approvers)
    .bind(people.among)
    .bind(people.opens)
    .bind(accepts)
    .bind(max_size)
    .bind(one.only)
    .bind(one.always)
    .bind(formula.as_ref().map(Json))
    .bind(tells_history)
    .bind(searchable)
    .bind(numbering.as_ref().map(Json))
    .fetch_one(tx.conn())
    .await?;
    numbers::keep_going(tx, before, &field).await?;
    if input.multiple && !before.multiple {
        duplicates::check_free(tx, before).await?;
    }
    if !input.multiple {
        check_single(tx, tables, &properties, id).await?;
    }
    restructure(tx, tables, &properties).await?;
    if !before.keeps_values(&field) {
        modules::check_reach(tx).await?;
    }
    let field = check_formula(tx, target.as_deref(), field).await?;
    events::record(tx, objects::FIELD_UPDATED, schema_id).await?;
    Ok(field)
}

/// Refuses a single value for a field that had several, while a record does.
async fn check_single(
    tx: &mut TenantTx,
    tables: &[&Table],
    before: &Properties,
    id: Uuid,
) -> Result<()> {
    if !before.fields.iter().any(|f| f.id == id && f.multiple) {
        return Ok(());
    }
    let mut count = reference::uses_of_field(tx, id).await?.several;
    for table in tables {
        let Some(query) = before.several(table, id) else {
            continue;
        };
        // Until the end, nobody gives another value to a record.
        lock_records(tx, table).await?;
        let found: i64 = sqlx::query_scalar(AssertSqlSafe(query))
            .fetch_one(tx.conn())
            .await?;
        count += found;
    }
    if count > 0 {
        return Err(Error::conflict(Common::SeveralValues { count }).on("multiple"));
    }
    Ok(())
}

/// Archives or restores a field. Stored values are kept in both cases.
pub async fn set_field_archived(
    tx: &mut TenantTx,
    tables: &[&Table],
    schema_id: Uuid,
    id: Uuid,
    archived: bool,
) -> Result<Field> {
    if archived {
        // Nobody would see what keeps two records from being saved.
        let before: Option<Field> =
            sqlx::query_as("SELECT * FROM schemas.fields WHERE id = $1 AND schema_id = $2")
                .bind(id)
                .bind(schema_id)
                .fetch_optional(tx.conn())
                .await?;
        duplicates::check_free(tx, &before.ok_or(Error::NotFound)?).await?;
    }
    let before = properties(tx).await?;
    let field: Field = sqlx::query_as(
        "UPDATE schemas.fields
         SET archived_at = CASE WHEN $3 THEN COALESCE(archived_at, now()) END
         WHERE id = $1 AND schema_id = $2 RETURNING *",
    )
    .bind(id)
    .bind(schema_id)
    .bind(archived)
    .fetch_optional(tx.conn())
    .await?
    .ok_or(Error::NotFound)?;
    if field.always_one {
        // Nobody saw what it was meanwhile.
        restructure(tx, tables, &before).await?;
    }
    let kind = if archived {
        objects::FIELD_ARCHIVED
    } else {
        objects::FIELD_RESTORED
    };
    events::record(tx, kind, schema_id).await?;
    Ok(field)
}
