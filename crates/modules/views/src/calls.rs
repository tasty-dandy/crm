//! What programs can do, however they call it: by its address ([`crate::routes`]) or as the
//! tool of an agent ([`crate::mcp`]).

use std::time::Duration;

use axum::http::HeaderMap;
use crm_kernel::{Context, Db, Permission, Result, TenantTx, note_view_read, views};
use crm_widgets::Component;
use serde::Deserialize;

use crate::contract::{Record, Records, View, Views};
use crate::listing;
use crate::menu::{self, Listed};
use crate::sheet::{self, Wanted};
use crate::teller::{self, Teller, Words};

/// Of a call: a program must not keep the database from the people.
const LONGEST: Duration = Duration::from_secs(10);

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

pub async fn all(db: &Db, ctx: &Context, headers: &HeaderMap) -> Result<Views> {
    let (_, views, _) = begin(db, ctx, headers).await?;
    let views = views.into_iter().map(|view| view.summary).collect();
    Ok(Views { views })
}

pub async fn describe(db: &Db, ctx: &Context, headers: &HeaderMap, view: &str) -> Result<View> {
    let (mut tx, views, mut teller) = begin(db, ctx, headers).await?;
    let view = menu::find(views, view)?;
    let told = listing::describe(&mut tx, &mut teller, &view).await?;
    note_view_read(db, ctx, &view.summary.name);
    Ok(told)
}

/// `parameters`: the filters by their name, with `sort`, `limit` and `offset`.
pub async fn records(
    db: &Db,
    ctx: &Context,
    headers: &HeaderMap,
    view: &str,
    parameters: Vec<(String, String)>,
) -> Result<Records> {
    let (mut tx, views, mut teller) = begin(db, ctx, headers).await?;
    let (tx, teller) = (&mut tx, &mut teller);
    let view = menu::find(views, view)?;
    let object = view.record.object.name;
    let listing = listing::listing(tx, object, view.columns.as_deref()).await?;
    let asked = listing::asked(tx, teller, &view, &listing, parameters).await?;
    let lines = views::lines(tx, object, &asked).await?;
    let (total, page) = (lines.total, asked.page);
    let records = teller.lines(tx, &listing.columns, lines).await?;
    note_view_read(db, ctx, &view.summary.name);
    Ok(Records {
        total,
        records,
        limit: page.limit,
        offset: page.offset,
    })
}

/// Which lines of a record to read: those at the top of each section without anything.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Opening {
    pub section: Option<String>,
    pub limit: Option<String>,
    pub offset: Option<String>,
}

pub async fn open(
    db: &Db,
    ctx: &Context,
    headers: &HeaderMap,
    components: &'static [Component],
    view: &str,
    key: &str,
    opening: Opening,
) -> Result<Record> {
    let (mut tx, views, mut teller) = begin(db, ctx, headers).await?;
    let view = menu::find(views, view)?;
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
    let id = teller::id(key)?;
    let (tx, teller) = (&mut tx, &mut teller);
    let opened = sheet::open(tx, ctx, teller, components, &view, id, &wanted).await?;
    note_view_read(db, ctx, &view.summary.name);
    Ok(opened)
}
