use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use chrono::{DateTime, Utc};
use crm_kernel::events::{self, Event};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::{Context, Db, Error, Reason, Result, TenantTx};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::model::{Contact, ContactAccount, ContactInput, ExtendedContact, LinkInput};
use crate::{ARCHIVE, READ, WRITE, store};

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}", get(detail).put(update))
        .route("/{id}/archive", post(archive))
        .route("/{id}/restore", post(restore))
        .route("/{id}/history", get(history))
        .route("/{id}/accounts", post(link))
        .route(
            "/{id}/accounts/{account_id}",
            put(update_link).delete(unlink),
        )
}

#[derive(Deserialize)]
struct ListQuery {
    search: Option<String>,
    /// Only those who work with this account.
    account_id: Option<Uuid>,
    /// `true` lists archived contacts instead of active ones.
    #[serde(default)]
    archived: bool,
    limit: Option<i64>,
    #[serde(default)]
    offset: i64,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "ContactSummary")]
struct Summary {
    #[serde(flatten)]
    contact: Contact,
    /// Empty for people who may not see accounts.
    accounts: Vec<ContactAccount>,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "ContactPage")]
struct Page {
    items: Vec<Summary>,
    total: i64,
}

async fn list(
    State(db): State<Db>,
    ctx: Context,
    Query(query): Query<ListQuery>,
) -> Result<Json<Page>> {
    let limit = query.limit.unwrap_or(50);
    if !(1..=200).contains(&limit) || query.offset < 0 {
        return Err(Error::invalid(Reason::OutOfRange { min: 1, max: 200 }).on("limit"));
    }
    if query.account_id.is_some() {
        ctx.require(crm_accounts::READ)?;
    }
    let search = query.search.map(|s| s.trim().to_owned());
    if search.as_ref().is_some_and(|s| s.contains('\0')) {
        return Err(Error::invalid(Reason::ForbiddenCharacter).on("search"));
    }
    let filter = store::Filter {
        search: search.filter(|s| !s.is_empty()),
        account_id: query.account_id,
        archived: query.archived,
        limit,
        offset: query.offset,
    };
    let mut tx = db.begin(&ctx, READ).await?;
    let (contacts, total) = store::list(&mut tx, &filter).await?;
    let ids: Vec<Uuid> = contacts.iter().map(|contact| contact.id).collect();
    let mut accounts = visible_accounts(&mut tx, &ctx, &ids).await?;
    let items = contacts
        .into_iter()
        .map(|contact| Summary {
            accounts: accounts.remove(&contact.id).unwrap_or_default(),
            contact,
        })
        .collect();
    Ok(Json(Page { items, total }))
}

async fn visible_accounts(
    tx: &mut TenantTx,
    ctx: &Context,
    contacts: &[Uuid],
) -> Result<std::collections::HashMap<Uuid, Vec<ContactAccount>>> {
    if ctx.allows(crm_accounts::READ) {
        store::accounts(tx, contacts).await
    } else {
        Ok(Default::default())
    }
}

#[derive(Deserialize, TS)]
#[ts(export, rename = "NewContact")]
struct CreateBody {
    contact: ContactInput,
    /// First account of the contact.
    account: Option<LinkInput>,
}

async fn create(
    State(db): State<Db>,
    ctx: Context,
    Json(body): Json<CreateBody>,
) -> Result<(StatusCode, Json<ExtendedContact>)> {
    if body.account.is_some() {
        ctx.require(crm_accounts::READ)?;
    }
    let mut tx = db.begin(&ctx, WRITE).await?;
    let contact = store::create(&mut tx, body.contact, body.account).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(contact)))
}

#[derive(Serialize, TS)]
#[ts(export, rename = "ContactDetail")]
struct Detail {
    #[serde(flatten)]
    contact: ExtendedContact,
    /// Empty for people who may not see accounts.
    accounts: Vec<ContactAccount>,
}

#[derive(Deserialize)]
struct DetailQuery {
    /// Shows the record as it was at that time.
    at: Option<DateTime<Utc>>,
}

async fn detail(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Query(query): Query<DetailQuery>,
) -> Result<Json<Detail>> {
    let mut tx = db.begin(&ctx, READ).await?;
    if let Some(at) = query.at {
        let (contact, mut accounts) = store::get_at(&mut tx, id, at).await?;
        if !ctx.allows(crm_accounts::READ) {
            accounts.clear();
        }
        return Ok(Json(Detail { contact, accounts }));
    }
    let contact = store::get_extended(&mut tx, id).await?;
    let mut accounts = visible_accounts(&mut tx, &ctx, &[id]).await?;
    Ok(Json(Detail {
        contact,
        accounts: accounts.remove(&id).unwrap_or_default(),
    }))
}

/// The version is the one the client last read.
#[derive(Deserialize, TS)]
#[ts(export, rename = "ContactUpdate")]
struct UpdateBody {
    version: i32,
    contact: ContactInput,
}

async fn update(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateBody>,
) -> Result<Json<ExtendedContact>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let contact = store::update(&mut tx, id, body.version, body.contact).await?;
    tx.commit().await?;
    Ok(Json(contact))
}

async fn archive(db: State<Db>, ctx: Context, id: Path<Uuid>) -> Result<Json<Contact>> {
    set_archived(db, ctx, id, true).await
}

async fn restore(db: State<Db>, ctx: Context, id: Path<Uuid>) -> Result<Json<Contact>> {
    set_archived(db, ctx, id, false).await
}

async fn set_archived(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    archived: bool,
) -> Result<Json<Contact>> {
    let mut tx = db.begin(&ctx, ARCHIVE).await?;
    let contact = store::set_archived(&mut tx, id, archived).await?;
    tx.commit().await?;
    Ok(Json(contact))
}

#[derive(Deserialize)]
struct HistoryQuery {
    /// Id of the last event already read.
    before: Option<i64>,
    limit: Option<i64>,
}

async fn history(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Query(query): Query<HistoryQuery>,
) -> Result<Json<Vec<Event>>> {
    let limit = query.limit.unwrap_or(100);
    if !(1..=100).contains(&limit) {
        return Err(Error::invalid(Reason::OutOfRange { min: 1, max: 100 }).on("limit"));
    }
    let mut tx = db.begin(&ctx, READ).await?;
    store::get(&mut tx, id).await?;
    let mut events = events::history(&mut tx, id, query.before, limit).await?;
    if !ctx.allows(crm_accounts::READ) {
        for event in &mut events {
            event
                .changes
                .retain(|change| change.table_name != "contacts.links");
        }
    }
    Ok(Json(events))
}

async fn link(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<LinkInput>,
) -> Result<StatusCode> {
    ctx.require(crm_accounts::READ)?;
    let mut tx = db.begin(&ctx, WRITE).await?;
    store::link(&mut tx, id, input).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "LinkUpdate")]
struct LinkUpdate {
    job_title: Option<String>,
}

async fn update_link(
    State(db): State<Db>,
    ctx: Context,
    Path((id, account_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<LinkUpdate>,
) -> Result<StatusCode> {
    ctx.require(crm_accounts::READ)?;
    let mut tx = db.begin(&ctx, WRITE).await?;
    store::update_link(&mut tx, id, account_id, input.job_title).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn unlink(
    State(db): State<Db>,
    ctx: Context,
    Path((id, account_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode> {
    ctx.require(crm_accounts::READ)?;
    let mut tx = db.begin(&ctx, WRITE).await?;
    store::unlink(&mut tx, id, account_id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
