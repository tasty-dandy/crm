use std::collections::BTreeMap;

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use chrono::{DateTime, Utc};
use crm_kernel::events::{self, Change, Event};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::{Context, Db, Error, Reason, Result, TenantTx};
use crm_schemas::{Creating, Heirs};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::model::{
    Contact, ContactAccount, ContactInput, Detail, ExtendedContact, LinkInput, LinkUpdate,
    NewContact,
};
use crate::reach::{EMAILS, PHONES, Reach};
use crate::{
    ARCHIVE, EMAIL_TABLE, LINKS, PHONE_TABLE, READ, TABLE, WRITE, anonymising, retention, store,
};

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/", get(list).post(create))
        .nest("/email-types", EMAILS.types.routes())
        .nest("/phone-types", PHONES.types.routes())
        .route("/retention", get(retention::show).put(retention::change))
        .route("/retention/keep", post(retention::keep_all))
        .route("/{id}", get(detail).put(update))
        .route("/{id}/archive", post(archive))
        .route("/{id}/restore", post(restore))
        .route("/{id}/history", get(history))
        .route(
            "/{id}/anonymise",
            get(anonymising::preview).post(anonymising::anonymise),
        )
        .route("/{id}/keep", post(retention::keep))
        .nest("/{id}/emails", EMAILS.routes())
        .nest("/{id}/phones", PHONES.routes())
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
    assigned_user_id: Option<Uuid>,
    /// Only those with a value that does not respect what this property asks.
    off_rule: Option<Uuid>,
    /// Only those that a calculated field comes from: the field, then its record.
    counted_by: Option<String>,
    /// Key of a guard that they meet.
    guard: Option<String>,
    /// `true` lists archived contacts instead of active ones.
    #[serde(default)]
    archived: bool,
    /// A calculated field: `extended.revenue`.
    sort: Option<String>,
    #[serde(default)]
    descending: bool,
    limit: Option<i64>,
    #[serde(default)]
    offset: i64,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "ContactSummary")]
struct Summary {
    #[serde(flatten)]
    contact: Contact,
    emails: Vec<Reach>,
    phones: Vec<Reach>,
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
    Query(all): Query<BTreeMap<String, String>>,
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
        assigned_user_id: query.assigned_user_id,
        off_rule: query.off_rule,
        counted_by: query.counted_by,
        by: crm_schemas::by_field(query.sort.as_deref(), query.descending),
        guard: query.guard,
        people: crm_schemas::people_asked(&all),
        archived: query.archived,
        limit,
        offset: query.offset,
    };
    let mut tx = db.begin(&ctx, READ).await?;
    let (contacts, total) = store::list(&mut tx, &ctx, &filter).await?;
    let ids: Vec<Uuid> = contacts.iter().map(|contact| contact.id).collect();
    let mut emails = EMAILS.of(&mut tx, &ids).await?;
    let mut phones = PHONES.of(&mut tx, &ids).await?;
    let mut accounts = visible_accounts(&mut tx, &ctx, &ids).await?;
    let items = contacts
        .into_iter()
        .map(|contact| Summary {
            emails: emails.remove(&contact.id).unwrap_or_default(),
            phones: phones.remove(&contact.id).unwrap_or_default(),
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

async fn create(
    State(db): State<Db>,
    ctx: Context,
    Query(creating): Query<Creating>,
    Json(new): Json<NewContact>,
) -> Result<(StatusCode, Json<ExtendedContact>)> {
    if new.account.is_some() {
        ctx.require(crm_accounts::READ)?;
    }
    let mut tx = db.begin(&ctx, WRITE).await?;
    let contact = store::create(&mut tx, new).await?;
    // The form has them: whoever makes the contact saw them.
    let given = [EMAIL_TABLE.name, PHONE_TABLE.name];
    crm_schemas::created(&mut tx, TABLE.name, contact.contact.id, creating, &given).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(contact)))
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
        let mut detail = store::get_at(&mut tx, id, at).await?;
        if !ctx.allows(crm_accounts::READ) {
            detail.accounts.clear();
        }
        return Ok(Json(detail));
    }
    let contact = store::get_extended(&mut tx, id).await?;
    let mut accounts = visible_accounts(&mut tx, &ctx, &[id]).await?;
    Ok(Json(Detail {
        anonymised: anonymising::done(&mut tx, id).await?,
        contact,
        emails: EMAILS.of_one(&mut tx, id).await?,
        phones: PHONES.of_one(&mut tx, id).await?,
        accounts: accounts.remove(&id).unwrap_or_default(),
        specializations: crm_schemas::specializations(&mut tx, &TABLE, id).await?,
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
    let mut tx = db.begin(&ctx, READ).await?;
    ctx.require(crm_schemas::edit_needs(&mut tx, TABLE.target, WRITE).await?)?;
    let needs = Some(WRITE);
    let contact = store::update(&mut tx, id, body.version, body.contact, needs).await?;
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
    let linked = |change: &Change| {
        let row = change.after.as_ref().or(change.before.as_ref())?;
        row["account_id"].as_str()?.parse::<Uuid>().ok()
    };
    let is_link = |change: &Change| change.table_name == LINKS.name;
    let changes = events.iter().flat_map(|event| &event.changes);
    let accounts: Vec<Uuid> = changes
        .filter(|change| is_link(change))
        .filter_map(linked)
        .collect();
    let seen = if ctx.allows(crm_accounts::READ) {
        crm_accounts::names(&mut tx, &accounts).await?
    } else {
        Default::default()
    };
    for event in &mut events {
        event.changes.retain(|change| {
            !is_link(change) || linked(change).is_some_and(|id| seen.contains_key(&id))
        });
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

async fn update_link(
    State(db): State<Db>,
    ctx: Context,
    Path((id, account_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<LinkUpdate>,
) -> Result<StatusCode> {
    ctx.require(crm_accounts::READ)?;
    let mut tx = db.begin(&ctx, READ).await?;
    ctx.require(crm_schemas::edit_needs(&mut tx, LINKS.target, WRITE).await?)?;
    store::update_link(&mut tx, (id, account_id), input, Some(WRITE)).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn unlink(
    State(db): State<Db>,
    ctx: Context,
    Path((id, account_id)): Path<(Uuid, Uuid)>,
    Query(query): Query<BTreeMap<String, String>>,
) -> Result<StatusCode> {
    ctx.require(crm_accounts::READ)?;
    let mut tx = db.begin(&ctx, WRITE).await?;
    store::unlink(&mut tx, id, account_id, &Heirs::asked(&query)?).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
