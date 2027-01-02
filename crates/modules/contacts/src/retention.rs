//! Nobody is kept for ever: a contact about whom nothing happened for as long as the company
//! chose is anonymised, and it is told long before. Accounts are not people: they stay.
//!
//! What counts is a change of their record, something linked to it, and a message received
//! that speaks of them. Opening their record does not. See [`crm_kernel::retention`], that
//! does the same for any type of record.

use std::collections::HashMap;

use axum::extract::State;
use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use crm_kernel::actions::Action;
use crm_kernel::culture::Names;
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::retention::leaving::{self, Kept, Since, Told};
use crm_kernel::retention::{self, Asked as Page};
use crm_kernel::{Context, Db, Permission, Result, TenantTx};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::{TABLE, objects, store};

const CONTACTS: Names = Names::new("Contacts", "Contacts", "Contactos", "Kontakte", "Contatti");

/// How they leave. Any change of their record counts, whoever makes it: an account or an
/// e-mail that a program adds too.
pub async fn kept(tx: &mut TenantTx) -> Result<Kept> {
    let leading = crm_schemas::leading_to(tx, TABLE.target).await?.into_iter();
    Ok(Kept {
        object: &objects::OBJECTS[0],
        names: CONTACTS.into(),
        years: Some(retention::chosen(tx).await?),
        since: Since::Activity,
        own_date: "updated_at",
        // The screens do not tell: this one is always asked how long.
        personal: 0,
        empties: true,
        archived: false,
        but: None,
        leading: leading
            .map(|(table, column)| (table, Some(column)))
            .collect(),
        emails: vec!["SELECT contact_id AS record_id, value AS said FROM contacts.emails".into()],
        phones: vec![
            "SELECT contact_id AS record_id, kernel.phone_mark(value) AS said
             FROM contacts.phones"
                .into(),
        ],
        kept: objects::CONTACT_KEPT,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RetentionAction {
    Change,
    KeepAll,
    Keep,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ContactRetention")]
pub struct Retention {
    /// What the company chose.
    years: i32,
    /// How many contacts will be anonymised, and some of them, the first ones first.
    total: i64,
    items: Vec<Leaving>,
    actions: Vec<Action<RetentionAction>>,
}

/// Someone who will be anonymised if nothing happens.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ContactLeaving")]
struct Leaving {
    #[serde(flatten)]
    one: Row,
    /// Names of the accounts that they work with.
    accounts: Vec<String>,
    actions: Vec<Action<RetentionAction>>,
}

#[derive(Debug, Serialize, TS)]
struct Row {
    id: Uuid,
    first_name: Option<String>,
    last_name: String,
    last_at: DateTime<Utc>,
    due_at: DateTime<Utc>,
}

#[derive(Deserialize)]
pub struct Asked {
    /// Tells those that would be added with this duration, rather than those of today.
    years: Option<i32>,
    limit: Option<i64>,
    #[serde(default)]
    offset: i64,
}

#[derive(sqlx::FromRow)]
struct Called {
    id: Uuid,
    first_name: Option<String>,
    last_name: String,
}

pub async fn show(
    State(db): State<Db>,
    ctx: Context,
    Query(asked): Query<Asked>,
) -> Result<Json<Retention>> {
    let page = Page {
        limit: asked.limit,
        offset: asked.offset,
    };
    let page = page.check()?;
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let years = retention::years(&tx).await?;
    let mut kept = kept(&mut tx).await?;
    leaving::announce(&mut tx, &kept).await?;
    let told = match asked.years {
        Some(wanted) => {
            retention::check(wanted)?;
            kept.years = Some(wanted);
            Told::NotYet
        }
        None => Told::Already,
    };
    let (total, rows) = leaving::page(&mut tx, &kept, told, page).await?;
    let ids: Vec<Uuid> = rows.iter().map(|one| one.id).collect();
    let called: Vec<Called> = sqlx::query_as(
        "SELECT id, first_name, last_name FROM contacts.contacts WHERE id = ANY ($1)",
    )
    .bind(&ids)
    .fetch_all(tx.conn())
    .await?;
    let mut called: HashMap<_, _> = called.into_iter().map(|one| (one.id, one)).collect();
    let mut accounts = store::accounts(&mut tx, &ids).await?;
    // It is told from now on.
    tx.commit().await?;
    let can = asked.years.is_none();
    let items = rows.into_iter().filter_map(|one| {
        let who = called.remove(&one.id)?;
        let accounts = accounts.remove(&one.id).unwrap_or_default();
        Some(Leaving {
            accounts: accounts.into_iter().map(|of| of.name).collect(),
            actions: if can {
                vec![keep_action(years)]
            } else {
                Vec::new()
            },
            one: Row {
                id: one.id,
                first_name: who.first_name,
                last_name: who.last_name,
                last_at: one.last_at,
                due_at: one.due_at,
            },
        })
    });
    Ok(Json(Retention {
        years,
        total,
        items: items.collect(),
        actions: if can { page_actions() } else { Vec::new() },
    }))
}

fn page_actions() -> Vec<Action<RetentionAction>> {
    let change = Names::new(
        "Changer la durée",
        "Change the duration",
        "Cambiar el plazo",
        "Dauer ändern",
        "Cambia la durata",
    );
    vec![
        Action::new(RetentionAction::Change, change, None),
        Action::new(RetentionAction::KeepAll, leaving::KEEP_ALL, None),
    ]
}

fn keep_action(years: i32) -> Action<RetentionAction> {
    Action::new(RetentionAction::Keep, leaving::keep_names(years), None)
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ContactRetentionInput")]
pub struct Input {
    years: i32,
}

/// Whoever goes because of that is told from now on, and stays for 30 days at least.
pub async fn change(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<Input>,
) -> Result<StatusCode> {
    retention::set(&db, &ctx, input.years).await?;
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let kept = kept(&mut tx).await?;
    leaving::announce(&mut tx, &kept).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Their time starts again from now.
pub async fn keep(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    retention::years(&tx).await?;
    let kept = kept(&mut tx).await?;
    leaving::keep(&mut tx, &kept, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The same for all those who were told.
pub async fn keep_all(State(db): State<Db>, ctx: Context) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    retention::years(&tx).await?;
    let kept = kept(&mut tx).await?;
    leaving::keep_all(&mut tx, &kept).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
