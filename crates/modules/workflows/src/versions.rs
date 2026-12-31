//! The versions of a workflow that records follow now: how many, and which ones.
//!
//! How many is the same for whoever sees this type of record: an old version that seems
//! unused, and is not, would mislead. Those that the person does not see are never told
//! one by one.

use chrono::{DateTime, Utc};
use crm_guards::Catalogue;
use crm_kernel::culture::Labels;
use crm_kernel::records::RecordType;
use crm_kernel::{Error, Result, TenantTx};
use serde::Serialize;
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::model::Definition;
use crate::store;

/// SQL of the name of a record, whose table is `t`.
pub fn name_of(kind: &RecordType) -> String {
    let title = kind.object.title.iter();
    let title: Vec<_> = title.map(|key| format!("t.\"{key}\"")).collect();
    format!("concat_ws(' ', {})", title.join(", "))
}

/// Most records that are told at once.
const PAGE: i64 = 50;

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "WorkflowVersion")]
pub struct Version {
    /// None as long as nothing followed it.
    id: Option<Uuid>,
    version: i32,
    /// Names of its steps, in order.
    steps: Vec<Labels>,
    /// The one of the workflow as it is now: what starts takes it.
    is_current: bool,
    /// The records in progress. None for whoever does not see this type of record.
    records: Option<Tally>,
}

#[derive(Debug, Default, Serialize, TS)]
#[ts(export, rename = "WorkflowVersionRecords")]
struct Tally {
    #[ts(type = "number")]
    all: i64,
    /// Among them, those that the person does not see.
    #[ts(type = "number")]
    hidden: i64,
}

fn names(definition: &Definition) -> Vec<Labels> {
    let steps = definition.steps.iter();
    steps.map(|step| step.labels.clone()).collect()
}

/// The version of today, then the others that still have records, the latest first.
pub async fn of(tx: &mut TenantTx, workflow: Uuid) -> Result<Vec<Version>> {
    let workflows = store::all(tx).await?;
    let now = workflows.into_iter().find(|one| one.id == workflow);
    let now = now.ok_or(Error::NotFound)?;
    let catalogue = Catalogue::load(tx).await?;
    let kind = catalogue.record(&now.object).map_err(Error::conflict)?;
    let table = kind.object.table;
    let sees = tx.allows(kind.table.read);
    let seen = catalogue.seen(table, "t").unwrap_or("true".to_owned());
    let sql = format!(
        "SELECT v.id, v.number, v.labels, v.definition, count(DISTINCT i.record_id),
                count(DISTINCT i.record_id) FILTER (WHERE NOT COALESCE({seen}, false))
         FROM workflows.versions v
             JOIN workflows.instances i ON i.version_id = v.id AND i.ended_at IS NULL
             JOIN {table} t ON t.id = i.record_id
         WHERE v.workflow_id = $1
         GROUP BY v.id ORDER BY v.number DESC, v.id DESC"
    );
    type Row = (Uuid, i32, Json<Labels>, Json<Definition>, i64, i64);
    let found = sqlx::query_as(AssertSqlSafe(sql)).bind(workflow);
    let found: Vec<Row> = found.fetch_all(tx.conn()).await?;
    let mut current = Version {
        id: None,
        version: now.version,
        steps: names(&now.definition),
        is_current: true,
        records: sees.then(Tally::default),
    };
    let mut others = Vec::new();
    for (id, version, Json(labels), Json(definition), all, hidden) in found {
        let records = sees.then_some(Tally { all, hidden });
        if (version, &labels, &definition) == (now.version, &now.labels, &now.definition) {
            current.id = Some(id);
            current.records = records;
            continue;
        }
        others.push(Version {
            id: Some(id),
            version,
            steps: names(&definition),
            is_current: false,
            records,
        });
    }
    Ok([current].into_iter().chain(others).collect())
}

/// Records that follow a version now, those that started first before.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "WorkflowFollowers")]
pub struct Followers {
    records: Vec<Follower>,
    /// To ask for the next ones. None after the last one.
    next: Option<Uuid>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "WorkflowFollower")]
struct Follower {
    /// Of what follows the workflow: a record can do it several times at once.
    instance: Uuid,
    /// Of the record.
    id: Uuid,
    name: String,
    /// Name of the step where it is, and since when.
    step: Labels,
    entered_at: DateTime<Utc>,
}

/// Only those that the person sees. `after`: the last one that was read.
pub async fn followers(tx: &mut TenantTx, version: Uuid, after: Option<Uuid>) -> Result<Followers> {
    let sql = "SELECT object, definition FROM workflows.versions WHERE id = $1";
    let found: Option<(String, Json<Definition>)> = sqlx::query_as(sql)
        .bind(version)
        .fetch_optional(tx.conn())
        .await?;
    let (object, Json(definition)) = found.ok_or(Error::NotFound)?;
    let catalogue = Catalogue::load(tx).await?;
    let kind = catalogue.record(&object).map_err(|_| Error::NotFound)?;
    tx.context().require(kind.table.read)?;
    let table = kind.object.table;
    let seen = catalogue.seen(table, "t").unwrap_or("true".to_owned());
    let sql = format!(
        "SELECT i.id, t.id, {}, i.step, i.entered_at
         FROM workflows.instances i JOIN {table} t ON t.id = i.record_id
         WHERE i.version_id = $1 AND i.ended_at IS NULL AND {seen}
             AND ($2::uuid IS NULL OR i.id > $2)
         ORDER BY i.id LIMIT $3",
        name_of(kind),
    );
    type Row = (Uuid, Uuid, String, String, DateTime<Utc>);
    let mut found: Vec<Row> = sqlx::query_as(AssertSqlSafe(sql))
        .bind(version)
        .bind(after)
        .bind(PAGE + 1)
        .fetch_all(tx.conn())
        .await?;
    let more = found.len() as i64 > PAGE;
    found.truncate(PAGE as usize);
    let next = found.last().filter(|_| more).map(|last| last.0);
    let records = found
        .into_iter()
        .map(|(instance, id, name, step, entered_at)| Follower {
            instance,
            id,
            name,
            step: (definition.step(&step))
                .map(|step| step.labels.clone())
                .unwrap_or_default(),
            entered_at,
        });
    Ok(Followers {
        records: records.collect(),
        next,
    })
}
