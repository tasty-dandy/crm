//! The records of a workflow, for the one that follows it: those that its actions made,
//! and those that people added there. A transition can wait for them: how many meet a
//! guard, or what one of their fields adds up to.
//!
//! The workflow counts them, with every right: what a step waits for is the same whoever
//! looks. What is told of them is only what the person sees.

use chrono::{DateTime, Utc};
use crm_guards::{Catalogue, Conditions};
use crm_kernel::culture::Labels;
use crm_kernel::deeds::{Deed, ScreenAction};
use crm_kernel::{Context, Error, Result, TenantTx, events};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::Reason;
use crate::following::ADVANCING;
use crate::model::{Bound, Quantity, Records};
use crate::store::summed;

/// Most records that are told one by one.
const SHOWN: i64 = 20;

/// What a transition waits for, and where it is.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "FollowedRecords")]
pub struct Counted {
    /// Rank of the transition at this step.
    #[ts(type = "number")]
    pub transition: usize,
    /// Type of the records, one of them, and several.
    pub object: String,
    pub one: Labels,
    pub names: Labels,
    /// How many count now, and how many of them meet the guard.
    #[ts(type = "number")]
    pub all: i64,
    #[ts(type = "number")]
    pub met: i64,
    /// Name of this guard, and how many must meet it. None if only a total matters.
    pub expected: Option<Expected>,
    pub total: Option<TotalView>,
    /// Whether all of this is as expected.
    pub is_met: bool,
    /// Those that the person sees, the ones that hold the step back first.
    records: Vec<RecordView>,
    /// Those that the person does not see.
    #[ts(type = "number")]
    hidden: i64,
    /// The person can have such records.
    #[serde(skip)]
    pub can_add: bool,
    /// To add one. None for whoever cannot.
    #[ts(as = "Option<ScreenAction>")]
    pub add: Option<Deed>,
}

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, rename = "FollowedCount")]
pub struct Expected {
    guard: Labels,
    quantity: Quantity,
    least: Option<u32>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "FollowedTotal")]
pub struct TotalView {
    /// Name of the field.
    pub field: Labels,
    pub is: Bound,
    pub value: f64,
    /// None if the person does not see one of the records: it would tell of it.
    sum: Option<f64>,
    pub is_met: bool,
}

#[derive(Debug, sqlx::FromRow, Serialize, TS)]
#[ts(export, rename = "FollowedRecord")]
struct RecordView {
    id: Uuid,
    name: String,
    met: bool,
}

/// Adds records to those of the workflow. Nothing for one that is there already.
pub async fn attach(
    tx: &mut TenantTx,
    instance: Uuid,
    records: &[(&str, Uuid)],
    at: DateTime<Utc>,
) -> Result<bool> {
    let ids: Vec<Uuid> = records.iter().map(|_| Uuid::now_v7()).collect();
    let (objects, records): (Vec<&str>, Vec<Uuid>) = records.iter().copied().unzip();
    let added = sqlx::query(
        "INSERT INTO workflows.records (id, instance_id, object, record_id, added_at)
         SELECT one.id, $1, one.object, one.record, $2
         FROM unnest($3::uuid[], $4::text[], $5::uuid[]) one (id, object, record)
         ON CONFLICT (instance_id, record_id) DO NOTHING",
    )
    .bind(instance)
    .bind(at)
    .bind(ids)
    .bind(objects)
    .bind(records)
    .execute(tx.conn())
    .await?;
    Ok(added.rows_affected() > 0)
}

/// What the records are like, counted with every right.
#[derive(sqlx::FromRow)]
struct Tally {
    all: i64,
    met: i64,
    seen: i64,
    sum: f64,
    /// Whether the sum is as expected.
    enough: bool,
}

/// The SQL that finds the records of an instance, for one transition.
struct Query {
    /// To bind to the parameter of the conditions.
    input: Json<Value>,
    /// Name of the guard that they meet.
    guard: Option<Labels>,
    /// Whether a record is as expected.
    met: String,
    /// Whether the person sees it.
    seen: String,
    /// After FROM. The parameters are the instance, the type, then the conditions.
    from: String,
}

impl Query {
    async fn new(
        tx: &mut TenantTx,
        ctx: &Context,
        catalogue: &Catalogue,
        records: &Records,
        seen: String,
    ) -> Result<Self> {
        let guard = records.count.as_ref().map(|count| count.guard.as_str());
        let filter = records.filter.as_deref();
        let keys: Vec<_> = guard.into_iter().chain(filter).map(str::to_owned).collect();
        let conditions = Conditions::load(tx, ctx, catalogue, &keys, 3).await?;
        let sql = |key: Option<&str>| match key {
            Some(key) => conditions
                .sql(key, &records.object, "t")
                .map(|sql| format!("COALESCE(({sql}), false)"))
                .map_err(Error::conflict),
            None => Ok("true".to_owned()),
        };
        let record = catalogue.record(&records.object).map_err(Error::conflict)?;
        let from = format!(
            "workflows.records r JOIN {} t ON t.id = r.record_id
             WHERE r.instance_id = $1 AND r.object = $2 AND t.archived_at IS NULL
                 AND $3::jsonb IS NOT NULL AND {}",
            record.object.table,
            sql(filter)?,
        );
        Ok(Self {
            met: sql(guard)?,
            seen,
            from,
            guard: guard.and_then(|key| conditions.labels(key)).cloned(),
            input: conditions.input(),
        })
    }

    async fn tally(
        &self,
        tx: &mut TenantTx,
        catalogue: &Catalogue,
        instance: Uuid,
        records: &Records,
    ) -> Result<Tally> {
        let Self {
            met, seen, from, ..
        } = self;
        let total = records.total.as_ref();
        let value = match total {
            Some(total) => {
                let column = summed(catalogue, &records.object, &total.field);
                let column = column.ok_or_else(|| Error::conflict(Reason::UnknownField))?;
                format!("t.\"{column}\"::numeric")
            }
            None => "0::numeric".to_owned(),
        };
        let is = total.map_or("=", |total| total.is.sql());
        let sql = format!(
            "SELECT count(*) AS all, count(*) FILTER (WHERE met) AS met,
                    count(*) FILTER (WHERE seen) AS seen,
                    COALESCE(sum(value), 0)::float8 AS sum,
                    COALESCE(sum(value), 0) {is} $4::float8::numeric AS enough
             FROM (SELECT {met} AS met, {seen} AS seen, {value} AS value FROM {from}) one"
        );
        let found = sqlx::query_as(AssertSqlSafe(sql))
            .bind(instance)
            .bind(&records.object)
            .bind(&self.input)
            .bind(total.and_then(|total| total.value).unwrap_or_default());
        Ok(found.fetch_one(tx.conn()).await?)
    }

    /// Those that the person sees.
    async fn records(
        &self,
        tx: &mut TenantTx,
        title: &[&str],
        instance: Uuid,
        records: &Records,
    ) -> Result<Vec<RecordView>> {
        let Self {
            met, seen, from, ..
        } = self;
        let title: Vec<_> = title.iter().map(|key| format!("t.\"{key}\"")).collect();
        let none = (records.count.as_ref()).is_some_and(|one| one.quantity == Quantity::None);
        let order = if none { "DESC" } else { "ASC" };
        let sql = format!(
            "SELECT t.id, concat_ws(' ', {}) AS name, {met} AS met FROM {from} AND {seen}
             ORDER BY met {order}, r.added_at, r.record_id LIMIT {SHOWN}",
            title.join(", "),
        );
        let found = sqlx::query_as(AssertSqlSafe(sql))
            .bind(instance)
            .bind(&records.object)
            .bind(&self.input);
        Ok(found.fetch_all(tx.conn()).await?)
    }
}

impl Tally {
    fn is_met(&self, records: &Records) -> bool {
        let count = records.count.as_ref();
        count.is_none_or(|count| count.is_met(self.met, self.all))
            && (records.total.is_none() || self.enough)
    }
}

/// Whether the records of an instance are as a transition expects.
pub async fn is_met(tx: &mut TenantTx, instance: Uuid, records: &Records) -> Result<bool> {
    let looking = events::look(tx, ADVANCING);
    let ctx = tx.context().clone();
    let found = async {
        let catalogue = Catalogue::load(tx).await?;
        let query = Query::new(tx, &ctx, &catalogue, records, "true".to_owned()).await?;
        let tally = query.tally(tx, &catalogue, instance, records).await?;
        Ok(tally.is_met(records))
    }
    .await;
    looking.over(tx);
    found
}

/// The same, with what the person can know of them.
pub async fn look(
    tx: &mut TenantTx,
    instance: Uuid,
    transition: usize,
    records: &Records,
) -> Result<Counted> {
    let theirs = Catalogue::load(tx).await?;
    let kind = theirs.record(&records.object).map_err(Error::conflict)?;
    let seen = match tx.allows(kind.table.read) {
        true => theirs.seen(kind.object.table, "t"),
        false => Some("false".to_owned()),
    };
    let can_add = kind.write.is_some_and(|write| tx.allows(write));
    let looking = events::look(tx, ADVANCING);
    let ctx = tx.context().clone();
    let found = async {
        let catalogue = Catalogue::load(tx).await?;
        let seen = seen.unwrap_or("true".to_owned());
        let query = Query::new(tx, &ctx, &catalogue, records, seen).await?;
        let tally = query.tally(tx, &catalogue, instance, records).await?;
        let title = kind.object.title;
        let told = query.records(tx, title, instance, records).await?;
        let hidden = tally.all - tally.seen;
        let expected = records.count.as_ref().map(|count| Expected {
            guard: query.guard.clone().unwrap_or_default(),
            quantity: count.quantity,
            least: count.least,
        });
        let total = records.total.as_ref().map(|total| {
            let field = crm_guards::find(catalogue.all_of(&records.object), &total.field);
            TotalView {
                field: field.map(|field| field.labels.clone()).unwrap_or_default(),
                is: total.is,
                value: total.value.unwrap_or_default(),
                sum: (hidden == 0).then_some(tally.sum),
                is_met: tally.enough,
            }
        });
        Ok(Counted {
            transition,
            object: records.object.clone(),
            one: kind.object.names.into(),
            names: kind.table.names.into(),
            all: tally.all,
            met: tally.met,
            expected,
            total,
            is_met: tally.is_met(records),
            records: told,
            hidden,
            can_add,
            add: None,
        })
    }
    .await;
    looking.over(tx);
    found
}
