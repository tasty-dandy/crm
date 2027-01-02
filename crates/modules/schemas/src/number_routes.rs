//! The counters of the company, and what a rule gives before it is saved.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Extension, Router};
use crm_kernel::culture::{self, Labels};
use crm_kernel::duplicates::DuplicateRecord;
use crm_kernel::http::{Json, Path};
use crm_kernel::{Context, Db, Error, Permission, Result};
use crm_scripts::Reads;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::numbers::{self, Numbering, NumberingInput};
use crate::routes::Tables;
use crate::{WRITE, field_building, own, store};

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/counters", get(counters))
        .route("/counters/{field}/next", post(advance))
        .route("/numbers/{target}/try", post(try_it))
}

/// A counter, with the field that it numbers.
#[derive(Serialize, TS)]
#[ts(export)]
struct Counter {
    field: Uuid,
    key: String,
    /// Of the field.
    labels: Labels,
    /// What the schemas call its table, and what one of its records is called.
    target: String,
    one: Labels,
    #[ts(type = "number")]
    start: i64,
    /// The one that the next record gets, here.
    #[ts(type = "number")]
    next: i64,
}

async fn counters(
    State(db): State<Db>,
    Extension(known): Tables,
    ctx: Context,
) -> Result<Json<Vec<Counter>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let tables = own::tables(&mut tx, known).await?;
    let mut all = Vec::new();
    for field in numbers::counters(&mut tx).await? {
        let target = store::target_of(&mut tx, field.schema_id).await?;
        let mut tables = tables.iter();
        // That of a module that is archived counts nothing.
        let table = tables.find(|table| Some(table.target) == target.as_deref());
        let (Some(table), Some(numbering)) = (table, &field.numbering) else {
            continue;
        };
        all.push(Counter {
            next: numbers::next_for(&mut tx, &field).await?,
            field: field.id,
            key: numbering.counter.clone(),
            target: table.target.to_owned(),
            one: table.one.into(),
            start: numbering.start,
            labels: field.labels,
        });
    }
    Ok(Json(all))
}

#[derive(Deserialize, TS)]
#[ts(export)]
#[serde(deny_unknown_fields)]
struct CounterInput {
    /// The number of the next record.
    #[ts(type = "number")]
    next: i64,
}

async fn advance(
    State(db): State<Db>,
    ctx: Context,
    Path(field): Path<Uuid>,
    Json(input): Json<CounterInput>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let all = numbers::counters(&mut tx).await?;
    let field = all.iter().find(|one| one.id == field);
    numbers::advance(&mut tx, field.ok_or(Error::NotFound)?, input.next).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, TS)]
#[ts(export)]
#[serde(deny_unknown_fields)]
struct NumberTrial {
    /// The field, if it is there already.
    #[serde(default)]
    field: Option<Uuid>,
    /// Its name in English, for a new one.
    #[serde(default)]
    name: String,
    numbering: NumberingInput,
    /// The most recent one by default.
    #[serde(default)]
    record: Option<Uuid>,
}

/// What a field would be numbered with, and the number that a record would get.
#[derive(Serialize, TS)]
#[ts(export)]
struct NumberTried {
    numbering: Numbering,
    #[ts(type = "number")]
    next: i64,
    record: Option<DuplicateRecord>,
    /// None if the rule gives nothing for this record.
    number: Option<String>,
    /// Why, if the script tells.
    detail: Option<String>,
    /// The rule counts with no counter: the numbers will be the same.
    no_counter: bool,
}

async fn try_it(
    State(db): State<Db>,
    Extension(known): Tables,
    ctx: Context,
    Path(target): Path<String>,
    Json(asked): Json<NumberTrial>,
) -> Result<Json<NumberTried>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let tables = own::tables(&mut tx, known).await?;
    let mut tables = tables.into_iter();
    let table = tables.find(|table| table.target == target);
    let table = table.ok_or(Error::NotFound)?;
    let language = culture::reference(&mut tx).await?.language();
    let place = field_building::Place::at(&mut tx, known, &target, None).await?;
    let now = place.beside.iter().find(|one| Some(one.id) == asked.field);
    if asked.field.is_some() && now.is_none() {
        return Err(Error::NotFound);
    }
    let key = match now {
        Some(field) => field.key.clone(),
        None => field_building::key_for(&place, &asked.name),
    };
    let numbering = numbers::checked(
        &mut tx,
        (table.target, table.one.get(language)),
        (asked.field, &key),
        now.and_then(|field| field.numbering.as_ref()),
        asked.numbering,
    )
    .await?;
    let reads = crm_kernel::numbers::reads(&numbering.rule)?;
    let no_counter = reads.is_ok_and(|reads: Reads| reads.counters.is_empty());
    let next = numbers::next_of(&mut tx, &numbering.counter, numbering.start).await?;
    drop(tx);
    let tried = numbers::trial(&db, &ctx, table.target, &numbering, asked.record).await?;
    let (number, detail) = match tried.number {
        Ok(number) => (Some(number), None),
        Err(detail) => (None, detail),
    };
    Ok(Json(NumberTried {
        numbering,
        next,
        record: tried.record,
        number,
        detail,
        no_counter,
    }))
}
