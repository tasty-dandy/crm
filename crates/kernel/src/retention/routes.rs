//! What leaves soon, of every type of record: for the administrators, in production only.

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use ts_rs::TS;
use uuid::Uuid;

use super::leaving::{self, Kept, Since, Told};
use super::{Asked, years};
use crate::actions::Action;
use crate::culture::{Labels, Names};
use crate::http::{Json, Path, Query};
use crate::{Context, Db, Error, Permission, Result, TenantTx};

pub(crate) fn routes() -> Router<Db> {
    Router::new()
        .route("/retention", get(all))
        .route("/retention/{object}", get(one))
        .route("/retention/{object}/keep", post(keep_all))
        .route("/retention/{object}/{id}/keep", post(keep))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum KeepAction {
    KeepAll,
    Keep,
}

/// A type of record, and how long it is kept.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "KeptRecords")]
struct Type {
    object: String,
    /// Several of them.
    names: Labels,
    /// None: they stay for ever.
    years: Option<i32>,
    /// The date that it is counted from. None: their last activity.
    since: Option<Labels>,
    /// How many of its fields say who someone is.
    personal: usize,
    /// Whether something of them is emptied then. Otherwise, they are only archived.
    empties: bool,
    /// How many leave soon.
    #[ts(type = "number")]
    soon: i64,
    /// How many stay because their date is empty.
    #[ts(type = "number")]
    undated: i64,
    /// The type itself is archived, or its module.
    archived: bool,
}

impl Type {
    async fn read(tx: &mut TenantTx, kept: &Kept) -> Result<Self> {
        leaving::announce(tx, kept).await?;
        let (soon, _) = leaving::page(tx, kept, Told::Already, (0, 0)).await?;
        Ok(Self {
            object: kept.object.name.to_owned(),
            names: kept.names.clone(),
            years: kept.years,
            since: match &kept.since {
                Since::Date { names, .. } if kept.years.is_some() => Some(names.clone()),
                _ => None,
            },
            personal: kept.personal,
            empties: kept.empties,
            soon,
            undated: match kept.years {
                Some(_) => leaving::undated(tx, kept).await?,
                None => 0,
            },
            archived: kept.archived,
        })
    }
}

async fn all(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Type>>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    years(&tx).await?;
    let mut all = Vec::new();
    for kept in super::kept(&mut tx).await? {
        all.push(Type::read(&mut tx, &kept).await?);
    }
    // They are told from now on.
    tx.commit().await?;
    Ok(Json(all))
}

/// Those of a type that leave if nothing happens, the first ones first.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "LeavingRecords")]
struct Page {
    #[serde(flatten)]
    #[ts(flatten)]
    of: Type,
    items: Vec<Leaving>,
    actions: Vec<Action<KeepAction>>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "LeavingRecord")]
struct Leaving {
    id: Uuid,
    name: String,
    /// What the time is counted from.
    last_at: DateTime<Utc>,
    /// The date of the record, when it is counted from there. None: `last_at` is the last
    /// activity, or when someone kept it.
    date: Option<NaiveDate>,
    due_at: DateTime<Utc>,
    actions: Vec<Action<KeepAction>>,
}

async fn find(tx: &mut TenantTx, object: &str) -> Result<Kept> {
    let mut all = super::kept(tx).await?.into_iter();
    all.find(|one| one.object.name == object)
        .ok_or(Error::NotFound)
}

async fn one(
    State(db): State<Db>,
    ctx: Context,
    Path(object): Path<String>,
    Query(asked): Query<Asked>,
) -> Result<Json<Page>> {
    let page = asked.check()?;
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    years(&tx).await?;
    let kept = find(&mut tx, &object).await?;
    let of = Type::read(&mut tx, &kept).await?;
    let (_, rows) = leaving::page(&mut tx, &kept, Told::Already, page).await?;
    tx.commit().await?;
    let longer: Option<Names> = kept.years.map(leaving::keep_names);
    let items = rows.into_iter().map(|one| Leaving {
        id: one.id,
        name: one.name,
        last_at: one.last_at,
        date: one.date,
        due_at: one.due_at,
        actions: longer
            .map(|names| Action::new(KeepAction::Keep, names, None))
            .into_iter()
            .collect(),
    });
    let keep_all = Action::new(KeepAction::KeepAll, leaving::KEEP_ALL, None);
    Ok(Json(Page {
        items: items.collect(),
        actions: if of.soon > 0 {
            vec![keep_all]
        } else {
            Vec::new()
        },
        of,
    }))
}

/// Its time starts again from now.
async fn keep(
    State(db): State<Db>,
    ctx: Context,
    Path((object, id)): Path<(String, Uuid)>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    years(&tx).await?;
    let kept = find(&mut tx, &object).await?;
    leaving::keep(&mut tx, &kept, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The same for all those that were told.
async fn keep_all(
    State(db): State<Db>,
    ctx: Context,
    Path(object): Path<String>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    years(&tx).await?;
    let kept = find(&mut tx, &object).await?;
    leaving::keep_all(&mut tx, &kept).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
