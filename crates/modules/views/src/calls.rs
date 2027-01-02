//! What programs can do, however they call it: by its address ([`crate::routes`]) or as the
//! tool of an agent ([`crate::mcp`]).

use std::time::Duration;

use axum::http::HeaderMap;
use crm_kernel::auth::check_change;
use crm_kernel::building::Wrong;
use crm_kernel::deeds::{Deed, Place};
use crm_kernel::merging as joined;
use crm_kernel::services::Caller;
use crm_kernel::{Context, Db, Error, Permission, Result, TenantTx, note_view_read};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::contract::{
    Action, ArchivedDuplicate, Doing, Done, Record, Records, SimilarRecord, View, Views,
};
use crate::deeds::{self, Outcome, wrongs_told};
use crate::menu::{self, Listed, Shows};
use crate::merging::{self, MERGE};
use crate::requests::{self, Request};
use crate::sheet::{self, Wanted};
use crate::teller::{self, Teller, Words};
use crate::{Program, batch, building, listing, modules, reason, telling};

/// Of a call: a program must not keep the database from the people.
const LONGEST: Duration = Duration::from_secs(10);

/// What the person has in the menu, and how to tell it to them.
pub async fn begin(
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
    let (_, views, teller) = begin(db, ctx, headers).await?;
    let last = views.len() + 1;
    let mut views: Vec<_> = views.into_iter().map(|view| view.summary).collect();
    views.extend(modules::is_seen(ctx).then(|| modules::summary(&teller, last)));
    Ok(Views { views })
}

pub async fn describe(db: &Db, ctx: &Context, headers: &HeaderMap, view: &str) -> Result<View> {
    // Before the rest: it is not in the same database.
    let batch = match modules::is_it(ctx, view) {
        true => Some(crm_kernel::batch(db, ctx).await?),
        false => None,
    };
    let (mut tx, views, mut teller) = begin(db, ctx, headers).await?;
    if let Some(batch) = batch {
        let summary = modules::summary(&teller, views.len() + 1);
        return modules::describe(&mut tx, &mut teller, summary, batch).await;
    }
    let view = menu::find(&mut tx, ctx, &teller.words, views, view).await?;
    let mut told = listing::describe(&mut tx, &mut teller, &view).await?;
    let place = Place::of(&mut tx, view.record.object.name, None).await?;
    let deeds = deeds::at(&mut tx, &place).await?;
    told.actions = telling::summaries(&teller.words, &deeds);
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
    if modules::is_it(ctx, view) {
        return modules::records(tx, teller, parameters).await;
    }
    let view = menu::find(tx, ctx, &teller.words, views, view).await?;
    let object = view.record.object.name;
    let (columns, lines, page) = match &view.shows {
        Shows::List { columns } => {
            let listing = listing::listing(tx, object, columns.as_deref()).await?;
            let asked =
                listing::asked(tx, teller, view.record.table.read, &listing, parameters).await?;
            let lines = listing::lines(tx, object, &listing, &asked).await?;
            (listing.columns, lines, asked.page)
        }
        Shows::Report { key } => {
            let (report, page) = listing::of_report(tx, key, parameters).await?;
            (report.columns, report.lines, page)
        }
    };
    let total = lines.total;
    let records = teller.lines(tx, &columns, lines).await?;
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
    /// With the history of the records that it comes from.
    #[serde(default)]
    pub sources: bool,
}

pub async fn open(
    db: &Db,
    ctx: &Context,
    headers: &HeaderMap,
    program: Program,
    view: &str,
    key: &str,
    opening: Opening,
) -> Result<Record> {
    let (mut tx, views, mut teller) = begin(db, ctx, headers).await?;
    let Opening {
        section,
        limit,
        offset,
        sources,
    } = opening;
    let chosen = limit.is_some() || offset.is_some();
    let page = listing::page(limit, offset)?;
    let wanted = Wanted {
        section,
        page: chosen.then_some(page),
        sources,
    };
    let (tx, teller) = (&mut tx, &mut teller);
    if modules::is_it(ctx, view) {
        let id = teller::id(key)?;
        let opened = modules::open(tx, ctx, teller, id, &wanted).await;
        let Err(Error::NotFound) = opened else {
            return opened;
        };
        // What is being changed is opened too, and is not in the same database.
        return batch::open(db, ctx, headers, id, &wanted).await;
    }
    let view = menu::find(tx, ctx, &teller.words, views, view).await?;
    let asked = teller::id(key)?;
    let id = joined::kept(tx, asked).await?;
    let components = program.components;
    let mut opened = sheet::open(tx, ctx, teller, components, &view, id, &wanted).await?;
    let place = Place::of(tx, view.record.object.name, Some(id)).await?;
    let deeds = deeds::at(tx, &place).await?;
    opened.merged_key = (id != asked).then_some(asked);
    opened.actions = telling::summaries(&teller.words, &deeds);
    note_view_read(db, ctx, &view.summary.name);
    Ok(opened)
}

/// Which action: that of a view, or of one of its records.
pub struct Chosen<'a> {
    pub view: &'a str,
    pub key: Option<&'a str>,
    pub action: &'a str,
}

impl Chosen<'_> {
    async fn place(&self, tx: &mut TenantTx, view: &Listed) -> Result<Place> {
        let id = self.id(tx).await?;
        Place::of(tx, view.record.object.name, id).await
    }

    /// The record that stands for it today, if it was merged.
    async fn id(&self, tx: &mut TenantTx) -> Result<Option<Uuid>> {
        match self.key {
            Some(key) => Ok(Some(joined::kept(tx, teller::id(key)?).await?)),
            None => Ok(None),
        }
    }

    /// One that the person does not see is refused as if it did not exist.
    async fn deed(&self, tx: &mut TenantTx, place: &Place) -> Result<Deed> {
        let mut deeds = deeds::at(tx, place).await?;
        deeds.retain(|deed| deed.is_allowed);
        let known: Vec<_> = deeds.iter().map(|deed| deed.key.clone()).collect();
        let mut deeds = deeds.into_iter();
        let deed = deeds.find(|deed| deed.key == self.action);
        match deed {
            Some(deed) => Ok(deed),
            None => {
                let gone = crm_kernel::deeds::gone(tx, place, self.action).await?;
                Err(gone.unwrap_or_else(|| reason::unknown_action(self.action, &known)))
            }
        }
    }
}

/// Tells what an action takes. Nothing changes. `given`: what the program has said so far.
pub async fn describe_action(
    db: &Db,
    ctx: &Context,
    headers: &HeaderMap,
    program: Program,
    chosen: Chosen<'_>,
    given: &Map<String, Value>,
) -> Result<Action> {
    if modules::is_it(ctx, chosen.view) {
        return match batch::is_it(&chosen) {
            true => batch::describe_action(db, ctx, headers).await,
            false => building::describe(db, ctx, headers, &chosen, given).await,
        };
    }
    let (mut tx, views, mut teller) = begin(db, ctx, headers).await?;
    let view = menu::find(&mut tx, ctx, &teller.words, views, chosen.view).await?;
    let (tx, teller) = (&mut tx, &mut teller);
    let place = chosen.place(tx, &view).await?;
    let deed = chosen.deed(tx, &place).await?;
    let asks = deeds::asks(tx, ctx, program.tables, &place, &deed.key, given).await?;
    let action = telling::action(tx, teller, &place, &deed, &asks).await?;
    note_view_read(db, ctx, &view.summary.name);
    Ok(action)
}

/// Does an action, as the person would on the screen.
pub async fn act(
    (db, ctx, caller): (&Db, &Context, &Caller),
    headers: &HeaderMap,
    program: Program,
    chosen: Chosen<'_>,
    doing: Doing,
) -> Result<Done> {
    check_change(db, ctx).await?;
    let Doing {
        values,
        request,
        override_reason,
    } = doing;
    let insisting = override_reason.map(|reason| ctx.clone().overriding(reason));
    let insisting = insisting.transpose()?;
    let ctx = insisting.as_ref().unwrap_or(ctx);
    let request = request.as_deref().map(Request::read).transpose()?;
    if modules::is_it(ctx, chosen.view) {
        return match batch::is_it(&chosen) {
            true => batch::act(db, ctx, &values).await,
            false => building::act((db, ctx, caller), headers, &chosen, &values, request).await,
        };
    }
    let (mut tx, views, mut teller) = begin(db, ctx, headers).await?;
    let view = menu::find(&mut tx, ctx, &teller.words, views, chosen.view).await?;
    let object = view.record.object.name;
    if let Some(request) = &request {
        let asked = json!([object, chosen.key, chosen.action, values]);
        if let Some(done) = requests::already_done(&mut tx, ctx, request.id, &asked).await? {
            let on = chosen.id(&mut tx).await?;
            return told(&mut tx, &view, &teller, on, done).await;
        }
    }
    let on = chosen.id(&mut tx).await?;
    if let Some(id) = on {
        match chosen.action {
            MERGE => {
                let place = chosen.place(&mut tx, &view).await?;
                merging::hold(&mut tx, &place, &values).await?;
            }
            _ => deeds::hold(&mut tx, &view.record, id).await?,
        }
    }
    let place = chosen.place(&mut tx, &view).await?;
    let mut deed = chosen.deed(&mut tx, &place).await?;
    if let Some(off) = deed.off.take() {
        return Err(off);
    }
    let asks = deeds::asks(&mut tx, ctx, program.tables, &place, &deed.key, &values).await?;
    if asks.version.is_some() {
        let seen = request.as_ref().and_then(|request| request.version.clone());
        let seen = seen.ok_or_else(reason::describe_first)?;
        if asks.version != Some(seen) {
            let now = telling::action(&mut tx, &mut teller, &place, &deed, &asks).await?;
            return Err(reason::changed_since(now));
        }
    }
    let known: Vec<_> = asks.fields.iter().map(|field| field.key.clone()).collect();
    let mut wrong: Vec<Wrong> = Vec::new();
    for key in values.keys().filter(|key| !known.contains(key)) {
        wrong.push(Wrong {
            field: key.clone(),
            error: reason::unknown_parameter(&known),
        });
    }
    let done = match deeds::run(&mut tx, program.tables, &place, &deed.key, &asks, &values).await? {
        Outcome::Done(done) => Some(done),
        Outcome::Wrong(others) => {
            wrong.extend(others);
            None
        }
    };
    let Some(done) = done.filter(|_| wrong.is_empty()) else {
        // Undone first: what was tried is not what the action starts from.
        drop(tx);
        return refused(db, ctx, headers, program, (chosen, &values), wrong).await;
    };
    if let Some(request) = request {
        requests::note(&mut tx, request.id, &done).await?;
    }
    let told = told(&mut tx, &view, &teller, on, done).await?;
    tx.commit().await?;
    Ok(told)
}

/// Everything that is wrong, with what the action takes. What was tried is already undone.
async fn refused(
    db: &Db,
    ctx: &Context,
    headers: &HeaderMap,
    program: Program,
    (chosen, given): (Chosen<'_>, &Map<String, Value>),
    wrong: Vec<Wrong>,
) -> Result<Done> {
    let action = describe_action(db, ctx, headers, program, chosen, given).await?;
    Err(reason::wrong_values(wrongs_told(wrong), action))
}

/// The same view if it shows such records.
/// `on`: the record that the action was on.
async fn told(
    tx: &mut TenantTx,
    view: &Listed,
    teller: &Teller,
    on: Option<Uuid>,
    done: crm_kernel::deeds::Done,
) -> Result<Done> {
    let view = match view.record.object.name == done.object {
        true => Some(view.summary.name.clone()),
        false => teller.view_of(&done.object),
    };
    let twins = match on == Some(done.id) {
        true => Vec::new(),
        false => crm_schemas::twins_of(tx, &done.object, done.id).await?,
    };
    let archived = twins.into_iter().map(|twin| ArchivedDuplicate {
        view: view.clone(),
        key: twin.id,
        name: twin.name,
        archived_at: twin.archived_at,
    });
    let similar = crm_schemas::similar_of(tx, &done.object, done.id).await?;
    let similar = similar.into_iter().map(|(one, archived)| SimilarRecord {
        view: view.clone(),
        key: one.id,
        name: one.name,
        archived,
    });
    Ok(Done {
        name: None,
        parts: None,
        note: None,
        tried: None,
        archived_duplicates: archived.collect(),
        similar: similar.collect(),
        view,
        key: done.id,
        shown: done.shown,
    })
}
