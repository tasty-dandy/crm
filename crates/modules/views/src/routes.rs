use std::time::Duration;

use axum::Router;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::routing::get;
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::{Context, Db, Permission, Result, TenantTx, note_view_read, views};
use crm_widgets::Component;
use serde::Deserialize;

use crate::contract::{Record, Records, View, Views};
use crate::listing::{self, ListingView};
use crate::menu::{self, Listed};
use crate::sheet::{self, Wanted};
use crate::teller::{self, Teller, Words};

/// Of a call: a program must not keep the database from the people.
const LONGEST: Duration = Duration::from_secs(10);

pub fn for_screens() -> Router<Db> {
    Router::new().route("/{object}", get(of_object))
}

#[derive(Deserialize)]
struct Chosen {
    /// What the settings of a page have, between commas.
    columns: Option<String>,
}

/// Every member can read it, like the definition of the properties.
async fn of_object(
    State(db): State<Db>,
    ctx: Context,
    Path(object): Path<String>,
    Query(chosen): Query<Chosen>,
) -> Result<Json<ListingView>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let chosen = chosen.columns.map(|all| {
        let keys = all.split(',').map(str::to_owned);
        keys.collect::<Vec<_>>()
    });
    let listing = listing::listing(&mut tx, &object, chosen.as_deref()).await?;
    Ok(Json(listing.into()))
}

/// Each address is in the contract: see [`crate::openapi`].
pub fn for_programs(components: &'static [Component]) -> Router<Db> {
    Router::new()
        .route("/views", get(all))
        .route("/views/{view}", get(describe))
        .route("/views/{view}/records", get(records))
        .route("/views/{view}/records/{key}", get(open))
        .layer(axum::Extension(Components(components)))
}

#[derive(Clone, Copy)]
struct Components(&'static [Component]);

/// What the person has in the menu, and how to tell it to them.
async fn begin(
    db: &Db,
    ctx: &Context,
    headers: &HeaderMap,
) -> Result<(TenantTx, Vec<Listed>, Teller)> {
    let mut tx = db.begin(ctx, Permission::Member).await?;
    tx.limit_time(LONGEST).await?;
    let words = Words::of(&mut tx, ctx, headers).await?;
    let views = menu::views(&mut tx, ctx, &words).await?;
    let teller = Teller::new(words, &views);
    Ok((tx, views, teller))
}

async fn all(State(db): State<Db>, ctx: Context, headers: HeaderMap) -> Result<Json<Views>> {
    let (_, views, _) = begin(&db, &ctx, &headers).await?;
    let views = views.into_iter().map(|view| view.summary).collect();
    Ok(Json(Views { views }))
}

async fn describe(
    State(db): State<Db>,
    ctx: Context,
    headers: HeaderMap,
    Path(view): Path<String>,
) -> Result<Json<View>> {
    let (mut tx, views, mut teller) = begin(&db, &ctx, &headers).await?;
    let view = menu::find(views, &view)?;
    let told = listing::describe(&mut tx, &mut teller, &view).await?;
    note_view_read(&db, &ctx, &view.summary.name);
    Ok(Json(told))
}

async fn records(
    State(db): State<Db>,
    ctx: Context,
    headers: HeaderMap,
    Path(view): Path<String>,
    Query(parameters): Query<Vec<(String, String)>>,
) -> Result<Json<Records>> {
    let (mut tx, views, mut teller) = begin(&db, &ctx, &headers).await?;
    let (tx, teller) = (&mut tx, &mut teller);
    let view = menu::find(views, &view)?;
    let object = view.record.object.name;
    let listing = listing::listing(tx, object, view.columns.as_deref()).await?;
    let asked = listing::asked(tx, teller, &view, &listing, parameters).await?;
    let lines = views::lines(tx, object, &asked).await?;
    let (total, page) = (lines.total, asked.page);
    let records = teller.lines(tx, &listing.columns, lines).await?;
    note_view_read(&db, &ctx, &view.summary.name);
    Ok(Json(Records {
        total,
        records,
        limit: page.limit,
        offset: page.offset,
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Opening {
    section: Option<String>,
    limit: Option<String>,
    offset: Option<String>,
}

async fn open(
    State(db): State<Db>,
    axum::Extension(Components(components)): axum::Extension<Components>,
    ctx: Context,
    headers: HeaderMap,
    Path((view, key)): Path<(String, String)>,
    Query(opening): Query<Opening>,
) -> Result<Json<Record>> {
    let (mut tx, views, mut teller) = begin(&db, &ctx, &headers).await?;
    let view = menu::find(views, &view)?;
    let Opening {
        section,
        limit,
        offset,
    } = opening;
    let chosen = limit.is_some() || offset.is_some();
    let page = listing::page(limit, offset)?;
    let wanted = Wanted {
        section,
        page: chosen.then_some(page),
    };
    let id = teller::id(&key)?;
    let (tx, teller) = (&mut tx, &mut teller);
    let opened = sheet::open(tx, &ctx, teller, components, &view, id, &wanted).await?;
    note_view_read(&db, &ctx, &view.summary.name);
    Ok(Json(opened))
}
