use std::collections::{BTreeMap, HashMap};

use crm_kernel::conditions::{self, Reading};
use crm_kernel::culture::{self, Labels};
use crm_kernel::measures::{self, Measure};
use crm_kernel::records::{EXTENDED, Way};
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{Context, Error, Result, TenantTx, events, quoted, views};
use serde::Serialize;
use serde_json::{Map, Value, json};
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::check::{self, Refused};
use crate::information::{self, Catalogue, Information, Kind, Place, Site, Via, read};
use crate::model::{Condition, Group, Guard, GuardDetail, GuardInput, GuardUpdate};
use crate::query::{Asked, Query};
use crate::{Filter, GUARD, Reason, Subject, check_value, objects};

const COLUMNS: &str = "id, key, object, other, labels, definition";

const SHOWN: &str = "NOT schemas.is_archived(object)";

/// Not those of what is archived: nobody can use them.
pub async fn all(tx: &mut TenantTx) -> Result<Vec<Guard>> {
    Ok(sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM guards.guards WHERE {SHOWN} ORDER BY id"
    )))
    .fetch_all(tx.conn())
    .await?)
}

pub async fn get(tx: &mut TenantTx, id: Uuid) -> Result<Guard> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM guards.guards WHERE id = $1 AND {SHOWN}"
    )))
    .bind(id)
    .fetch_optional(tx.conn())
    .await?
    .ok_or(Error::NotFound)
}

async fn find(tx: &mut TenantTx, key: &str) -> Result<Option<Guard>> {
    Ok(sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM guards.guards WHERE key = $1 AND {SHOWN}"
    )))
    .bind(key)
    .fetch_optional(tx.conn())
    .await?)
}

/// What the guards are called, by key.
pub async fn names(tx: &mut TenantTx) -> Result<HashMap<String, Labels>> {
    let all = all(tx).await?.into_iter();
    Ok(all.map(|guard| (guard.key, guard.labels)).collect())
}

/// What a guard is about: a type of record, or an event of the tenant. None for one that is
/// not there.
pub async fn object_of(tx: &mut TenantTx, key: &str) -> Result<Option<String>> {
    Ok(find(tx, key).await?.map(|guard| guard.object))
}

/// With what uses them, and what is wrong with them.
pub async fn details(tx: &mut TenantTx, guards: Vec<Guard>) -> Result<Vec<GuardDetail>> {
    let catalogue = Catalogue::load_with_values(tx).await?;
    let mut details = Vec::with_capacity(guards.len());
    for guard in guards {
        let mut definition = guard.definition.0.clone();
        let checked = check::check(
            &catalogue,
            &guard.object,
            guard.other.as_deref(),
            &mut definition,
        );
        details.push(GuardDetail {
            used_by: uses::of(tx, setting(&guard.key)).await?,
            problem: checked.err().map(|refused| refused.reason),
            guard,
        });
    }
    Ok(details)
}

/// Those that cannot be used as they are.
pub async fn unsound(tx: &mut TenantTx) -> Result<Vec<Usage>> {
    let catalogue = Catalogue::load_with_values(tx).await?;
    let mut unsound = Vec::new();
    for guard in all(tx).await? {
        let mut definition = guard.definition.0.clone();
        let other = guard.other.as_deref();
        if check::check(&catalogue, &guard.object, other, &mut definition).is_err() {
            unsound.push(Usage {
                object: GUARD,
                id: guard.id,
                labels: guard.labels,
            });
        }
    }
    Ok(unsound)
}

pub fn setting(key: &str) -> Setting<'_> {
    Setting {
        kind: GUARD,
        within: "",
        key,
    }
}

impl From<Refused> for Error {
    fn from(Refused { path, reason }: Refused) -> Self {
        Self::invalid(reason).on(path)
    }
}

/// Checks conditions, saved or not.
pub async fn checked(
    tx: &mut TenantTx,
    object: String,
    other: Option<String>,
    mut definition: Group,
) -> Result<(Catalogue, Guard)> {
    let catalogue = Catalogue::load_with_values(tx).await?;
    check::check(&catalogue, &object, other.as_deref(), &mut definition)?;
    let guard = Guard {
        id: Uuid::now_v7(),
        key: String::new(),
        object,
        other,
        labels: Labels::default(),
        definition: Json(definition),
    };
    Ok((catalogue, guard))
}

pub async fn create(tx: &mut TenantTx, input: GuardInput) -> Result<Guard> {
    // What it relies on is not deleted meanwhile, nor its name given.
    uses::lock(tx).await?;
    let language = culture::reference(tx).await?.language();
    let labels = input.labels.validated("labels", language)?;
    let (_, guard) = checked(tx, input.object, input.other, input.definition).await?;
    check_labels(tx, &guard.object, &labels, None).await?;
    if let Some(key) = &input.key {
        if !crm_schemas::is_key(key) {
            return Err(Error::invalid(Reason::GuardKeyFormat).on("key"));
        }
        // One that is archived keeps its key.
        let taken: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT FROM guards.guards WHERE key = $1)")
                .bind(key)
                .fetch_one(tx.conn())
                .await?;
        if taken {
            let key = key.clone();
            return Err(Error::conflict(Reason::GuardKeyTaken { key }).on("key"));
        }
    }
    let saved: Guard = sqlx::query_as(AssertSqlSafe(format!(
        "INSERT INTO guards.guards (id, key, object, other, labels, definition)
         VALUES ($1, COALESCE($2, guards.new_key($3)), $4, $5, $6, $7) RETURNING {COLUMNS}"
    )))
    .bind(guard.id)
    .bind(&input.key)
    .bind(labels.get(language))
    .bind(&guard.object)
    .bind(&guard.other)
    .bind(Json(&labels))
    .bind(&guard.definition)
    .fetch_one(tx.conn())
    .await?;
    events::record(tx, objects::GUARD_CREATED, saved.id).await?;
    Ok(saved)
}

/// Does nothing if it is already so.
pub async fn update(tx: &mut TenantTx, id: Uuid, input: GuardUpdate) -> Result<Guard> {
    uses::lock(tx).await?;
    let language = culture::reference(tx).await?.language();
    let labels = input.labels.validated("labels", language)?;
    let before = get(tx, id).await?;
    let (_, guard) = checked(tx, before.object, before.other, input.definition).await?;
    check_labels(tx, &guard.object, &labels, Some(id)).await?;
    let saved: Guard = sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE guards.guards SET labels = $2, definition = $3 WHERE id = $1 RETURNING {COLUMNS}"
    )))
    .bind(id)
    .bind(Json(&labels))
    .bind(&guard.definition)
    .fetch_one(tx.conn())
    .await?;
    events::record(tx, objects::GUARD_UPDATED, id).await?;
    Ok(saved)
}

pub async fn delete(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    let guard = get(tx, id).await?;
    uses::check_none(tx, setting(&guard.key)).await?;
    sqlx::query("DELETE FROM guards.guards WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(tx, objects::GUARD_DELETED, id).await
}

/// Two guards on the same type of record never have the same name.
async fn check_labels(
    tx: &mut TenantTx,
    object: &str,
    labels: &Labels,
    except: Option<Uuid>,
) -> Result<()> {
    let taken: Option<(String, String)> = sqlx::query_as(
        "SELECT language, theirs.value
         FROM guards.guards, jsonb_each_text(labels) theirs (language, value)
         JOIN jsonb_each_text($1) ours (language, value) USING (language)
         WHERE object = $2 AND id IS DISTINCT FROM $3
             AND schemas.plain_label(theirs.value) = schemas.plain_label(ours.value)
         LIMIT 1",
    )
    .bind(Json(labels))
    .bind(object)
    .bind(except)
    .fetch_optional(tx.conn())
    .await?;
    match taken {
        None => Ok(()),
        Some((language, name)) => {
            let error = Error::conflict(Reason::GuardExists { name });
            Err(error.on(format!("labels.{language}")))
        }
    }
}

/// The guards that rely on a property.
pub async fn relying_on(tx: &mut TenantTx, setting: &Setting<'_>) -> Result<Vec<Usage>> {
    let kinds = [PROPERTY, measures::OF_WORKFLOW, measures::OF_STEP];
    if !kinds.contains(&setting.kind) {
        return Ok(Vec::new());
    }
    let catalogue = Catalogue::load(tx).await?;
    let guards = all(tx).await?.into_iter();
    let relying = guards.filter(|guard| {
        let (object, conditions) = (&guard.object, &guard.definition.conditions);
        let search = Search {
            catalogue: &catalogue,
            other: guard.other.as_deref(),
            setting,
        };
        search.any(object, catalogue.known_of(object), conditions)
    });
    let usage = |guard: Guard| Usage {
        object: GUARD,
        id: guard.id,
        labels: guard.labels,
    };
    Ok(relying.map(usage).collect())
}

/// Kind of a property among the settings that others use.
const PROPERTY: &str = "schema.field";

/// Looks for a setting in conditions.
struct Search<'a> {
    catalogue: &'a Catalogue,
    /// Type of the other record.
    other: Option<&'a str>,
    setting: &'a Setting<'a>,
}

impl Search<'_> {
    /// Whether one of the conditions, at any depth, relies on it. `there` is what
    /// they can be about.
    fn any(&self, object: &str, there: &[Information], conditions: &[Condition]) -> bool {
        conditions.iter().any(|condition| match condition {
            Condition::Field {
                field,
                other,
                value,
                ..
            } => {
                let theirs = self.other.zip(other.as_deref());
                let measured = [(Some(field), value.as_ref()), (other.as_ref(), None)];
                let mut measured = measured.iter();
                let measured = measured.any(|(key, value)| {
                    key.is_some_and(|key| measures::relies_on(key, *value, self.setting))
                });
                measured
                    || self.is_property(there, field)
                    || theirs.is_some_and(|(object, key)| {
                        self.is_property(self.catalogue.known_of(object), key)
                    })
            }
            Condition::Group { conditions, .. } => self.any(object, there, conditions),
            Condition::Related {
                relation,
                conditions,
                ..
            } => (self.catalogue.link(object, relation))
                .is_ok_and(|link| self.any(object, &link.information, conditions)),
        })
    }

    fn is_property(&self, there: &[Information], key: &str) -> bool {
        let found = information::find(there, key).ok();
        let property = found.and_then(|information| information.property.as_ref());
        property.is_some_and(|property| {
            property.target == self.setting.within && property.key == self.setting.key
        })
    }
}

/// The guard with this key, for a type of record, and for a use that has this
/// type of other record or none.
async fn suited(
    tx: &mut TenantTx,
    key: &str,
    object: &str,
    has_other: impl FnOnce(&str) -> bool,
) -> Result<Guard> {
    let guard = find(tx, key).await?.filter(|guard| guard.object == object);
    let guard = guard.ok_or_else(|| Error::invalid(Reason::UnknownGuard))?;
    match &guard.other {
        Some(other) if !has_other(other) => Err(Error::invalid(Reason::OtherRecordNeeded)),
        _ => Ok(guard),
    }
}

/// Checks that a setting can use this guard on this type of record. `other` is
/// the type of the other record that it gives, if it gives one. The guard is not
/// deleted until the end of the transaction.
pub async fn check(tx: &mut TenantTx, key: &str, object: &str, other: Option<&str>) -> Result<()> {
    uses::lock(tx).await?;
    suited(tx, key, object, |needed| other == Some(needed)).await?;
    Ok(())
}

/// The same for several guards at once, each with where it is in what is being
/// saved.
pub async fn check_all(tx: &mut TenantTx, object: &str, guards: &[(String, &str)]) -> Result<()> {
    if guards.is_empty() {
        return Ok(());
    }
    uses::lock(tx).await?;
    let keys: Vec<_> = guards.iter().map(|(_, key)| (*key).to_owned()).collect();
    let known = find_all(tx, &keys).await?;
    for (path, key) in guards {
        let guard = known.get(*key).filter(|guard| guard.object == object);
        let reason = match guard {
            None => Reason::UnknownGuard,
            Some(guard) if guard.other.is_some() => Reason::OtherRecordNeeded,
            Some(_) => continue,
        };
        return Err(Error::invalid(reason).on(path));
    }
    Ok(())
}

/// The same where several things are known: each guard comes with all that it can be about
/// there. Every one that is refused.
pub async fn unsuited(
    tx: &mut TenantTx,
    guards: &[(String, &str, Vec<&str>)],
) -> Result<Vec<Error>> {
    if guards.is_empty() {
        return Ok(Vec::new());
    }
    uses::lock(tx).await?;
    let keys: Vec<_> = guards.iter().map(|(_, key, _)| (*key).to_owned()).collect();
    let known = find_all(tx, &keys).await?;
    let refused = guards.iter().filter_map(|(path, key, among)| {
        let guard = known.get(*key);
        let reason = match guard.filter(|guard| among.contains(&guard.object.as_str())) {
            None => Reason::UnknownGuard,
            Some(guard) if guard.other.is_some() => Reason::OtherRecordNeeded,
            Some(_) => return None,
        };
        Some(Error::invalid(reason).on(path))
    });
    Ok(refused.collect())
}

/// Whether a guard is met where several things are known, each with what it is: the first
/// one that the guard can be about says it. Without any, or if it is not there for this
/// person, the guard is not met.
pub async fn is_met_among(
    tx: &mut TenantTx,
    ctx: &Context,
    key: &str,
    known: &[(&str, Subject<'_>)],
) -> Result<bool> {
    let guard = find(tx, key).await?;
    let guard = guard.ok_or_else(|| Error::invalid(Reason::UnknownGuard))?;
    let Some((object, subject)) = known.iter().find(|(object, _)| *object == guard.object) else {
        return Ok(false);
    };
    match is_met(tx, ctx, key, object, *subject, None).await {
        Err(Error::NotFound) => Ok(false),
        met => met,
    }
}

async fn find_all(tx: &mut TenantTx, keys: &[String]) -> Result<HashMap<String, Guard>> {
    let guards: Vec<Guard> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM guards.guards WHERE key = ANY ($1) AND {SHOWN}"
    )))
    .bind(keys)
    .fetch_all(tx.conn())
    .await?;
    let guards = guards.into_iter();
    Ok(guards.map(|guard| (guard.key.clone(), guard)).collect())
}

/// Several guards for a single query of a module, that all share one parameter.
/// None of them compares with another record.
pub struct Conditions<'a> {
    query: Query<'a>,
    guards: HashMap<String, Guard>,
}

impl<'a> Conditions<'a> {
    /// `parameter` is the number of the one to bind [`Conditions::input`] to.
    pub async fn load(
        tx: &mut TenantTx,
        ctx: &'a Context,
        catalogue: &'a Catalogue,
        keys: &[String],
        parameter: usize,
    ) -> Result<Self> {
        Ok(Self {
            guards: find_all(tx, keys).await?,
            query: Query::new(catalogue, ctx, None, parameter),
        })
    }

    /// The condition of a guard for the rows called `row`, of this type of record.
    /// The query still has to keep to those that the person sees.
    pub fn sql(&self, key: &str, object: &str, row: &str) -> std::result::Result<String, Reason> {
        let guard = self.guards.get(key).filter(|guard| guard.object == object);
        self.query.row(guard.ok_or(Reason::UnknownGuard)?, row)
    }

    /// Name of one of them.
    pub fn labels(&self, key: &str) -> Option<&Labels> {
        self.guards.get(key).map(|guard| &guard.labels)
    }

    /// Once all the SQL is made.
    pub fn input(&self) -> Json<Value> {
        self.query.input(None, None)
    }

    /// The same SQL with the values in it, for a view: nothing is bound there. Only once all
    /// of it is made.
    pub fn with_values(&self, sql: &str) -> String {
        // No value is in the text, nor anything else that looks like a parameter.
        let values = quoted(&self.input().0.to_string());
        sql.replace(self.query.parameter(), &format!("{values}::jsonb"))
    }
}

/// Whether the person sees this record: one that they do not see does not exist
/// for them. Not about their permission to see this type of record.
async fn sees(tx: &mut TenantTx, catalogue: &Catalogue, object: &str, id: Uuid) -> Result<bool> {
    let Site { table, seen, .. } = catalogue.site(object).map_err(Error::conflict)?;
    let sql = format!("SELECT EXISTS (SELECT FROM {table} t WHERE t.id = $1 AND {seen})");
    let found = sqlx::query_scalar(AssertSqlSafe(sql)).bind(id);
    Ok(found.fetch_one(tx.conn()).await?)
}

/// The other record that a guard compares with, if the person sees it. It has no
/// value otherwise.
async fn other_seen(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    guard: &Guard,
    other: Option<Uuid>,
) -> Result<Option<Uuid>> {
    match (&guard.other, other) {
        (Some(object), Some(id)) if !sees(tx, catalogue, object, id).await? => Ok(None),
        _ => Ok(other),
    }
}

/// The condition of a guard for the rows called `row` in a query of a module,
/// whose input is bound to the parameter number `parameter`. The query still has to
/// keep to the records that the person sees: `TenantTx::owners_seen`.
pub async fn filter(
    tx: &mut TenantTx,
    ctx: &Context,
    key: &str,
    object: &str,
    other: Option<Uuid>,
    row: &str,
    parameter: usize,
) -> Result<Filter> {
    let guard = suited(tx, key, object, |_| other.is_some()).await?;
    let catalogue = Catalogue::load(tx).await?;
    let other = other_seen(tx, &catalogue, &guard, other).await?;
    let query = Query::new(&catalogue, ctx, guard.other.as_deref(), parameter);
    Ok(Filter {
        sql: query.row(&guard, row).map_err(Error::conflict)?,
        input: query.input(other, None),
    })
}

/// What a list is asked besides its own filters: a guard, and what the modules work out about
/// its records, see [`crm_kernel::measures`].
#[derive(Clone, Debug, Default)]
pub struct Narrowing {
    /// Key of a guard that they meet, for the person who asks.
    pub guard: Option<String>,
    /// This record alone.
    only: Option<Uuid>,
    /// Measures, each with the value that they have.
    by: Vec<(String, String)>,
    /// A measure, and whether the greatest come first.
    sort: Option<(String, bool)>,
}

impl Narrowing {
    /// What is in the address of a list: its filters, `sort`, and `descending` for the
    /// greatest first.
    pub fn read(guard: Option<String>, all: &BTreeMap<String, String>) -> Self {
        let descending = all.get("descending").is_some_and(|value| value == "true");
        let sort = all.get("sort").map(|sort| (sort.as_str(), descending));
        Self::new(guard, all, sort)
    }

    /// The same for a list that a program reads, with what was checked.
    pub fn of(asked: &views::Asked) -> Self {
        let sort = asked
            .sort
            .as_deref()
            .map(|sort| match sort.strip_prefix('-') {
                Some(sort) => (sort, true),
                None => (sort, false),
            });
        Self {
            only: asked.only,
            ..Self::new(asked.guard.clone(), &asked.filters, sort)
        }
    }

    /// Keeps what is about measures.
    fn new(
        guard: Option<String>,
        filters: &BTreeMap<String, String>,
        sort: Option<(&str, bool)>,
    ) -> Self {
        let by = filters.iter().filter(|(key, _)| Measure::is_one(key));
        let sort = sort.filter(|(key, _)| Measure::is_one(key));
        Self {
            guard,
            only: None,
            by: by
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect(),
            sort: sort.map(|(key, descending)| (key.to_owned(), descending)),
        }
    }

    /// The condition, for the rows called `row` in the query of a list, whose input is bound
    /// to the parameter number `parameter`. Then what comes first in its order: nothing, or a
    /// value and a comma.
    pub async fn sql(
        &self,
        tx: &mut TenantTx,
        ctx: &Context,
        object: &str,
        row: &str,
        parameter: usize,
    ) -> Result<(Filter, String)> {
        // An id has nothing to escape.
        let only = (self.only).map(|id| format!(" AND {row}.id = '{id}'"));
        let only = only.unwrap_or_default();
        if self.guard.is_none() && self.by.is_empty() && self.sort.is_none() {
            let mut none = Filter::none(parameter);
            none.sql.push_str(&only);
            return Ok((none, String::new()));
        }
        let guard = match &self.guard {
            Some(key) => Some(
                suited(tx, key, object, |_| false)
                    .await
                    .map_err(|error| error.on("guard"))?,
            ),
            None => None,
        };
        let catalogue = Catalogue::load(tx).await?;
        let query = Query::new(&catalogue, ctx, None, parameter);
        let known = catalogue.known_of(object);
        let mut values = Vec::new();
        for (key, value) in &self.by {
            let refused = |reason: Reason| Error::invalid(reason).on(key);
            let information = information::find(known, key).map_err(refused)?;
            let mut value = match information.kind {
                Kind::Boolean => value.parse().map_or(Value::Null, Value::Bool),
                _ => Value::String(value.clone()),
            };
            check_value(&catalogue, information, &mut value).map_err(refused)?;
            values.push((key.clone(), value));
        }
        let mut sql = query.with(object, values, row).map_err(Error::conflict)?;
        if let Some(guard) = &guard {
            let refused = |reason: Reason| Error::conflict(reason).on("guard");
            let met = query.row(guard, row).map_err(refused)?;
            sql = format!("{sql} AND {met}");
        }
        // The parameter is always used.
        sql = format!("{sql} AND ${parameter}::jsonb IS NOT NULL{only}");
        let order = match &self.sort {
            Some((key, descending)) => {
                let refused = |reason: Reason| Error::invalid(reason).on("sort");
                let information = information::find(known, key).map_err(refused)?;
                let value = information.measured(&format!("{row}.id"));
                let value = value.ok_or_else(|| refused(Reason::UnsuitedValue))?;
                // The steps come in the order of their workflow.
                let value = match information.kind {
                    Kind::Choice => {
                        let steps = information.choices.keys();
                        let steps: Vec<_> = steps.map(quoted).collect();
                        format!(
                            "array_position(ARRAY[{}]::text[], {value})",
                            steps.join(", ")
                        )
                    }
                    _ => value,
                };
                let way = if *descending { "DESC" } else { "ASC" };
                format!("{value} {way} NULLS LAST, ")
            }
            None => String::new(),
        };
        let input = query.input(None, None);
        Ok((Filter { sql, input }, order))
    }
}

/// What the modules work out about these records, by their id then by key: see
/// [`crm_kernel::measures`]. Only for those that the person sees, and for what there is.
pub async fn measured(
    tx: &mut TenantTx,
    object: &str,
    ids: &[Uuid],
    keys: &[String],
) -> Result<HashMap<Uuid, Map<String, Value>>> {
    if ids.is_empty() || keys.is_empty() {
        return Ok(HashMap::new());
    }
    let catalogue = Catalogue::load(tx).await?;
    let known = catalogue.known_of(object).iter();
    let known = known.filter(|one| keys.contains(&one.key));
    let known: Vec<_> = known
        .filter_map(|one| Some((&one.key, one.measured("t.id")?)))
        .collect();
    let Site {
        table, seen, read, ..
    } = catalogue.site(object).map_err(Error::conflict)?;
    tx.context().require(read)?;
    let values: Vec<_> = known
        .iter()
        .map(|(_, sql)| format!("to_jsonb({sql})"))
        .collect();
    let sql = format!(
        "SELECT t.id, jsonb_build_array({}) FROM {table} t WHERE t.id = ANY ($1) AND {seen}",
        values.join(", ")
    );
    let found: Vec<(Uuid, Json<Vec<Value>>)> = sqlx::query_as(AssertSqlSafe(sql))
        .bind(ids)
        .fetch_all(tx.conn())
        .await?;
    let found = found.into_iter().map(|(id, Json(values))| {
        let keys = known.iter().map(|(key, _)| (*key).clone());
        (id, keys.zip(values).collect())
    });
    Ok(found.collect())
}

/// The same for a module that knows no guard, only their keys.
pub async fn condition(
    tx: &mut TenantTx,
    asked: &conditions::Asked<'_>,
) -> Result<conditions::Condition> {
    let guard = suited(tx, asked.key, asked.object, |_| false).await?;
    let catalogue = Catalogue::load(tx).await?;
    let ctx = tx.context().clone();
    let query = Query::new(&catalogue, &ctx, None, asked.parameter);
    let reads = Reads::of(&catalogue, &guard);
    Ok(conditions::Condition {
        sql: match asked.draft {
            Some(draft) => query.draft(&guard, draft),
            None => query.row(&guard, asked.row),
        }
        .map_err(Error::conflict)?,
        input: query.input(None, asked.draft),
        is_about_person: guard.depends_on_who_looks(),
        reads: reads.rows,
        properties: reads.properties,
        labels: guard.labels,
    })
}

/// What a guard reads besides its own record, and the properties that it looks at.
#[derive(Default)]
struct Reads {
    rows: Vec<Reading>,
    properties: Vec<(&'static str, String)>,
}

impl Reads {
    fn of(catalogue: &Catalogue, guard: &Guard) -> Self {
        let mut reads = Self::default();
        let (object, conditions) = (&guard.object, &guard.definition.conditions);
        reads.add(catalogue, object, catalogue.known_of(object), conditions);
        reads
    }

    fn add(
        &mut self,
        catalogue: &Catalogue,
        object: &str,
        there: &[Information],
        conditions: &[Condition],
    ) {
        for condition in conditions {
            match condition {
                Condition::Field { field, .. } => {
                    let Ok(found) = information::find(there, field) else {
                        continue;
                    };
                    match (&found.property, &found.place) {
                        (Some(property), _) => {
                            let property = (property.target, property.key.clone());
                            self.properties.push(property);
                        }
                        // The values of a property are a part of its record. The rows of a
                        // linked table are not.
                        (None, Place::Rows { table, owner, .. }) => {
                            self.rows.push(Reading {
                                table: table.clone(),
                                way: Way::Back(owner),
                            });
                        }
                        (None, Place::Measure(_)) => {
                            self.rows.push(Reading {
                                table: measures::TABLE.to_owned(),
                                way: Way::Back(measures::RECORD),
                            });
                        }
                        (None, Place::Column(_)) => {}
                    }
                }
                Condition::Group { conditions, .. } => {
                    self.add(catalogue, object, there, conditions);
                }
                Condition::Related {
                    relation,
                    conditions,
                    ..
                } => {
                    let Ok(link) = catalogue.link(object, relation) else {
                        continue;
                    };
                    let (table, way) = match link.via {
                        Via::Records { table, way, .. } => (table, way),
                        Via::Rows { table, owner } => (table, Way::Back(owner)),
                        Via::Owner { table, column } => (table, Way::Column(column)),
                    };
                    let table = table.to_owned();
                    self.rows.push(Reading { table, way });
                    self.add(catalogue, object, &link.information, conditions);
                }
            }
        }
    }
}

/// Whether a record meets a guard, for this person.
pub async fn is_met(
    tx: &mut TenantTx,
    ctx: &Context,
    key: &str,
    object: &str,
    subject: Subject<'_>,
    other: Option<Uuid>,
) -> Result<bool> {
    let guard = suited(tx, key, object, |_| other.is_some()).await?;
    let catalogue = Catalogue::load(tx).await?;
    let other = other_seen(tx, &catalogue, &guard, other).await?;
    let query = Query::new(&catalogue, ctx, guard.other.as_deref(), 1);
    let id = match subject {
        Subject::Saved(id) => Some(id),
        Subject::Sent(_) => None,
        Subject::Draft(draft) => draft["id"].as_str().and_then(|id| id.parse().ok()),
    };
    if let Some(id) = id
        && !sees(tx, &catalogue, object, id).await?
    {
        return Err(Error::NotFound);
    }
    let (sql, input) = match subject {
        Subject::Saved(id) => {
            let table = catalogue.site(object).map_err(Error::conflict)?.table;
            let met = query.row(&guard, "t").map_err(Error::conflict)?;
            (
                format!("SELECT {met} FROM {table} t WHERE t.id = '{id}'"),
                query.input(other, None),
            )
        }
        Subject::Draft(draft) => {
            let met = query.draft(&guard, draft).map_err(Error::conflict)?;
            (format!("SELECT {met}"), query.input(other, Some(draft)))
        }
        Subject::Sent(values) => {
            // Its fields are those of a schema, as the properties of a record.
            let draft = json!({ EXTENDED: values });
            let met = query.draft(&guard, &draft).map_err(Error::conflict)?;
            (format!("SELECT {met}"), query.input(other, Some(&draft)))
        }
    };
    sqlx::query_scalar(AssertSqlSafe(sql))
        .bind(input)
        .fetch_optional(tx.conn())
        .await?
        .ok_or(Error::NotFound)
}

/// How many records meet some conditions, among those not archived.
#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export, rename = "GuardCount")]
pub struct Count {
    pub met: i64,
    pub total: i64,
}

/// How many records meet a guard now, and would no longer with these conditions, among those
/// not archived. All of them: what this guard gives does not depend on who looks.
pub async fn leaving(
    tx: &mut TenantTx,
    ctx: &Context,
    catalogue: &Catalogue,
    guard: &Guard,
    next: &Guard,
) -> Result<i64> {
    let Site { table, open, .. } = catalogue.site(&guard.object).map_err(Error::invalid)?;
    let (now, then) = (
        Query::new(catalogue, ctx, None, 1),
        Query::new(catalogue, ctx, None, 2),
    );
    // One that names something deleted lets nothing in.
    let Ok(met) = now.row(guard, "t") else {
        return Ok(0);
    };
    let still = then.row(next, "t").map_err(Error::invalid)?;
    Ok(sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT count(*) FROM {table} t
         WHERE {open} AND ({met}) AND NOT ({still})
           AND ($1::jsonb IS NULL OR $2::jsonb IS NULL OR true)"
    )))
    .bind(now.input(None, None))
    .bind(then.input(None, None))
    .fetch_one(tx.conn())
    .await?)
}

pub async fn count(
    tx: &mut TenantTx,
    ctx: &Context,
    catalogue: &Catalogue,
    guard: &Guard,
    other: Option<Uuid>,
) -> Result<Count> {
    let site = catalogue.site(&guard.object).map_err(Error::invalid)?;
    ctx.require(site.read)?;
    let other = other_seen(tx, catalogue, guard, other).await?;
    let query = Query::new(catalogue, ctx, guard.other.as_deref(), 1);
    let met = query.row(guard, "t").map_err(Error::invalid)?;
    let Site {
        table, open, seen, ..
    } = site;
    Ok(sqlx::query_as(AssertSqlSafe(format!(
        "SELECT count(*) FILTER (WHERE {met}) AS met, count(*) AS total
         FROM {table} t WHERE {open} AND {seen}"
    )))
    .bind(query.input(other, None))
    .fetch_one(tx.conn())
    .await?)
}

/// Why a record meets a guard or not.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "GuardOutcome")]
pub struct Outcome {
    pub met: bool,
    /// For related records: those that the person may see.
    #[ts(type = "number | null")]
    pub found: Option<i64>,
    /// Those that meet the conditions, among them.
    #[ts(type = "number | null")]
    pub matching: Option<i64>,
    /// One for each condition of a group.
    pub conditions: Vec<Outcome>,
}

pub async fn try_on(
    tx: &mut TenantTx,
    ctx: &Context,
    catalogue: &Catalogue,
    guard: &Guard,
    record_id: Uuid,
    other: Option<Uuid>,
) -> Result<Outcome> {
    let record = catalogue.record(&guard.object).map_err(Error::invalid)?;
    ctx.require(read(record))?;
    let other = other_seen(tx, catalogue, guard, other).await?;
    let query = Query::new(catalogue, ctx, guard.other.as_deref(), 1);
    let asked = query.explained(guard, "t").map_err(Error::invalid)?;
    let answers = asked.iter().map(|(asked, sql)| match asked {
        Asked::Met => format!("({sql})::int::bigint"),
        Asked::Found | Asked::Matching => format!("({sql})::bigint"),
    });
    let answers = answers.collect::<Vec<_>>().join(", ");
    let table = record.object.table;
    let seen = catalogue.seen(table, "t").unwrap_or("true".to_owned());
    let answers: Vec<i64> = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT ARRAY[{answers}] FROM {table} t WHERE t.id = $2 AND {seen}"
    )))
    .bind(query.input(other, None))
    .bind(record_id)
    .fetch_optional(tx.conn())
    .await?
    .ok_or(Error::NotFound)?;
    let mut answers = answers.into_iter();
    let met = answers.next() == Some(1);
    Ok(Outcome {
        met,
        found: None,
        matching: None,
        conditions: outcomes(&guard.definition.conditions, &mut answers),
    })
}

/// In the order of [`Query::explained`].
fn outcomes(conditions: &[Condition], answers: &mut impl Iterator<Item = i64>) -> Vec<Outcome> {
    let conditions = conditions.iter();
    conditions
        .map(|condition| {
            let met = answers.next() == Some(1);
            let (found, matching) = match condition {
                Condition::Related { .. } => (answers.next(), answers.next()),
                _ => (None, None),
            };
            Outcome {
                met,
                found,
                matching,
                conditions: match condition {
                    Condition::Group { conditions, .. } => outcomes(conditions, answers),
                    _ => Vec::new(),
                },
            }
        })
        .collect()
}

/// A record to try a guard on.
#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export, rename = "GuardRecord")]
pub struct Record {
    id: Uuid,
    name: String,
}

/// The first records whose name contains this, among those not archived.
pub async fn records(
    tx: &mut TenantTx,
    ctx: &Context,
    object: &str,
    search: &str,
    id: Option<Uuid>,
) -> Result<Vec<Record>> {
    let catalogue = Catalogue::load(tx).await?;
    let record = catalogue.record(object);
    let record = record.map_err(|reason| Error::invalid(reason).on("object"))?;
    ctx.require(read(record))?;
    let name = format!("concat_ws(' ', {})", record.object.title.join(", "));
    let table = record.object.table;
    let seen = catalogue.seen(table, "t").unwrap_or("true".to_owned());
    Ok(sqlx::query_as(AssertSqlSafe(format!(
        "SELECT id, {name} AS name FROM {table} t
         WHERE {seen} AND CASE
               WHEN $2::uuid IS NOT NULL THEN t.id = $2
               ELSE archived_at IS NULL
                    AND strpos(schemas.plain_label({name}), schemas.plain_label($1)) > 0
             END
         ORDER BY lower({name}), id LIMIT 10"
    )))
    .bind(search)
    .bind(id)
    .fetch_all(tx.conn())
    .await?)
}
