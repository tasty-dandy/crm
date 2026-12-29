//! The industries of the accounts: a tree that each tenant makes its own.
//! Everyone who sees the accounts reads it, only administrators change it.
//!
//! Archiving an industry withdraws everything below it from the choices. The
//! accounts that have one of them keep it.

use std::collections::HashMap;

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use chrono::{DateTime, Utc};
use crm_kernel::culture::{self, Labels, Language};
use crm_kernel::events::EventType;
use crm_kernel::http::{Json, Path};
use crm_kernel::{
    Context, Db, Error, Held, Kept, Permission, Reason as Common, Removal, Result, SettingsState,
    TenantTx, events, quoted,
};
use crm_schemas::{VALUES, values_of};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::types::Json as Jsonb;
use ts_rs::TS;
use uuid::Uuid;

use crate::{READ, Reason, objects};

/// Beyond, nobody finds their way in the tree.
const MAX_LEVELS: usize = 5;

pub const LIST: &str = "accounts.industries";

#[derive(Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Industry {
    id: Uuid,
    /// Never changes, whatever its name.
    key: String,
    /// The one it is a part of.
    parent_id: Option<Uuid>,
    #[sqlx(json)]
    labels: Labels,
    /// Among those of the same parent.
    position: i32,
    archived_at: Option<DateTime<Utc>>,
    /// An account has it: it can only be archived.
    used: bool,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct IndustryInput {
    labels: Labels,
    parent_id: Option<Uuid>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Order {
    parent_id: Option<Uuid>,
    industries: Vec<Uuid>,
}

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/", get(list).post(add))
        .route("/uses", get(uses))
        .route("/order", put(reorder))
        .route("/{id}", put(update).delete(delete))
        .route("/{id}/archive", post(archive))
        .route("/{id}/restore", post(restore))
}

/// All of them. Those of the same parent are in order.
struct Tree(Vec<Industry>);

impl Tree {
    async fn read(tx: &mut TenantTx) -> Result<Self> {
        let all = sqlx::query_as(
            "SELECT i.id, i.key, i.parent_id, i.labels, i.position, i.archived_at,
                    EXISTS (SELECT FROM accounts.accounts a WHERE a.industry_id = i.id) AS used
             FROM schemas.list_values i WHERE i.list = $1 ORDER BY i.position, i.id",
        )
        .bind(LIST)
        .fetch_all(tx.conn())
        .await?;
        Ok(Self(all))
    }

    /// The tree, that nobody else changes or uses until the end of the
    /// transaction.
    async fn read_locked(tx: &mut TenantTx) -> Result<Self> {
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('accounts.industries', 0))")
            .execute(tx.conn())
            .await?;
        Self::read(tx).await
    }

    fn find(&self, id: Uuid) -> Result<&Industry> {
        self.0.iter().find(|i| i.id == id).ok_or(Error::NotFound)
    }

    fn children(&self, parent_id: Option<Uuid>) -> impl Iterator<Item = &Industry> {
        self.0.iter().filter(move |i| i.parent_id == parent_id)
    }

    /// The industry, then the one it is a part of, and so on.
    fn path(&self, id: Uuid) -> Vec<&Industry> {
        let mut path = Vec::new();
        let mut next = Some(id);
        while let Some(industry) = next.and_then(|id| self.0.iter().find(|i| i.id == id)) {
            path.push(industry);
            next = industry.parent_id;
        }
        path
    }

    /// Number of levels from this industry down.
    fn height(&self, id: Uuid) -> usize {
        1 + self
            .children(Some(id))
            .map(|child| self.height(child.id))
            .max()
            .unwrap_or(0)
    }

    /// Checks that something can be put under this parent: a new industry, or
    /// one with everything below it.
    fn check_parent(&self, parent_id: Option<Uuid>, moved: Option<Uuid>) -> Result<()> {
        let Some(parent_id) = parent_id else {
            return Ok(());
        };
        let refuse = |reason| Err(Error::invalid(reason).on("parent_id"));
        let path = self.path(parent_id);
        if path.is_empty() {
            return refuse(Reason::UnknownIndustry);
        }
        if path.iter().any(|i| Some(i.id) == moved) {
            return refuse(Reason::IndustryInItself);
        }
        if path.iter().any(|i| i.archived_at.is_some()) {
            return refuse(Reason::IndustryArchived);
        }
        if path.len() + moved.map_or(1, |id| self.height(id)) > MAX_LEVELS {
            return refuse(Reason::TooManyLevels { max: MAX_LEVELS });
        }
        Ok(())
    }

    /// Where to add something under this parent: at the end.
    fn end_of(&self, parent_id: Option<Uuid>) -> i32 {
        let positions = self.children(parent_id).map(|i| i.position + 1);
        positions.max().unwrap_or(0)
    }
}

/// Checks that an account can get this industry, which cannot go until the
/// end of the transaction. `current` is the one it has: accepted even archived.
pub async fn check(tx: &mut TenantTx, id: Option<Uuid>, current: Option<Uuid>) -> Result<()> {
    let Some(id) = id.filter(|id| Some(*id) != current) else {
        return Ok(());
    };
    sqlx::query("SELECT pg_advisory_xact_lock_shared(hashtextextended('accounts.industries', 0))")
        .execute(tx.conn())
        .await?;
    let archived: Option<bool> = sqlx::query_scalar(
        "WITH RECURSIVE path AS (
             SELECT id, parent_id, archived_at FROM schemas.list_values
             WHERE id = $1 AND list = $2
             UNION
             SELECT i.id, i.parent_id, i.archived_at
             FROM schemas.list_values i JOIN path p ON i.id = p.parent_id
         ) SELECT bool_or(archived_at IS NOT NULL) FROM path",
    )
    .bind(id)
    .bind(LIST)
    .fetch_one(tx.conn())
    .await?;
    let reason = match archived {
        Some(false) => return Ok(()),
        Some(true) => Reason::IndustryArchived,
        None => Reason::UnknownIndustry,
    };
    Err(Error::invalid(reason).on("industry_id"))
}

/// Within the same parent, one name is one industry. "Other" can be in several.
async fn check_labels(
    tx: &mut TenantTx,
    labels: &Labels,
    parent_id: Option<Uuid>,
    except: Option<Uuid>,
) -> Result<()> {
    let taken: Option<(String, String, bool)> = sqlx::query_as(
        "SELECT language, theirs.value, archived_at IS NOT NULL
         FROM schemas.list_values, jsonb_each_text(labels) theirs (language, value)
         JOIN jsonb_each_text($3) ours (language, value) USING (language)
         WHERE id IS DISTINCT FROM $1 AND list = $4 AND parent_id IS NOT DISTINCT FROM $2
             AND schemas.plain_label(theirs.value) = schemas.plain_label(ours.value)
         LIMIT 1",
    )
    .bind(except)
    .bind(parent_id)
    .bind(Jsonb(labels))
    .bind(LIST)
    .fetch_optional(tx.conn())
    .await?;
    match taken {
        None => Ok(()),
        Some((language, name, archived)) => {
            let reason = Reason::IndustryExists { name, archived };
            Err(Error::conflict(reason).on(format!("labels.{language}")))
        }
    }
}

async fn reference(tx: &mut TenantTx) -> Result<Language> {
    Ok(culture::reference(tx).await?.language())
}

/// Ends a change, and answers with the tree as it became.
async fn done(mut tx: TenantTx, event: EventType, id: Uuid) -> Result<Json<Vec<Industry>>> {
    events::record(&mut tx, event, id).await?;
    let tree = Tree::read(&mut tx).await?;
    tx.commit().await?;
    Ok(Json(tree.0))
}

async fn list(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Industry>>> {
    let mut tx = db.begin(&ctx, READ).await?;
    Ok(Json(Tree::read(&mut tx).await?.0))
}

/// How many accounts have each industry, by id.
async fn uses(State(db): State<Db>, ctx: Context) -> Result<Json<HashMap<Uuid, i64>>> {
    let mut tx = db.begin(&ctx, READ).await?;
    let counts: Vec<(Uuid, i64)> = sqlx::query_as(
        "SELECT industry_id, count(*) FROM accounts.accounts
         WHERE industry_id IS NOT NULL GROUP BY industry_id",
    )
    .fetch_all(tx.conn())
    .await?;
    Ok(Json(counts.into_iter().collect()))
}

async fn add(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<IndustryInput>,
) -> Result<(StatusCode, Json<Vec<Industry>>)> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let language = reference(&mut tx).await?;
    let labels = input.labels.validated("labels", language)?;
    let tree = Tree::read_locked(&mut tx).await?;
    tree.check_parent(input.parent_id, None)?;
    check_labels(&mut tx, &labels, input.parent_id, None).await?;
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO schemas.list_values (id, list, key, parent_id, labels, position)
         VALUES ($1, $2, schemas.new_key($2, $3), $4, $5, $6)",
    )
    .bind(id)
    .bind(LIST)
    .bind(labels.get(language))
    .bind(input.parent_id)
    .bind(Jsonb(&labels))
    .bind(tree.end_of(input.parent_id))
    .execute(tx.conn())
    .await?;
    let tree = done(tx, objects::INDUSTRY_ADDED, id).await?;
    Ok((StatusCode::CREATED, tree))
}

/// Renames an industry, or moves it elsewhere with everything below it.
async fn update(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<IndustryInput>,
) -> Result<Json<Vec<Industry>>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let language = reference(&mut tx).await?;
    let labels = input.labels.validated("labels", language)?;
    let tree = Tree::read_locked(&mut tx).await?;
    let before = tree.find(id)?;
    let mut position = before.position;
    if input.parent_id != before.parent_id {
        tree.check_parent(input.parent_id, Some(id))?;
        position = tree.end_of(input.parent_id);
    }
    check_labels(&mut tx, &labels, input.parent_id, Some(id)).await?;
    sqlx::query(
        "UPDATE schemas.list_values SET parent_id = $2, labels = $3, position = $4 WHERE id = $1",
    )
    .bind(id)
    .bind(input.parent_id)
    .bind(Jsonb(labels))
    .bind(position)
    .execute(tx.conn())
    .await?;
    done(tx, objects::INDUSTRY_UPDATED, id).await
}

/// Puts the active industries of a parent in the given order.
async fn reorder(
    State(db): State<Db>,
    ctx: Context,
    Json(order): Json<Order>,
) -> Result<Json<Vec<Industry>>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let tree = Tree::read_locked(&mut tx).await?;
    let siblings = tree.children(order.parent_id);
    let active = siblings.filter(|i| i.archived_at.is_none());
    let mut expected: Vec<Uuid> = active.map(|i| i.id).collect();
    let mut given = order.industries.clone();
    expected.sort();
    given.sort();
    if given != expected {
        return Err(Error::conflict(Common::ListChanged));
    }
    let Some(first) = order.industries.first() else {
        return Ok(Json(tree.0));
    };
    sqlx::query(
        "UPDATE schemas.list_values i SET position = o.position::int - 1
         FROM unnest($1::uuid[]) WITH ORDINALITY o (id, position)
         WHERE i.id = o.id AND i.position <> o.position - 1",
    )
    .bind(&order.industries)
    .execute(tx.conn())
    .await?;
    done(tx, objects::INDUSTRY_REORDERED, *first).await
}

/// Deletes an industry that no account has, with nothing below it.
async fn delete(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Industry>>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let tree = Tree::read_locked(&mut tx).await?;
    if tree.find(id)?.used {
        return Err(Error::conflict(Reason::IndustryUsed));
    }
    if tree.children(Some(id)).next().is_some() {
        return Err(Error::conflict(Reason::IndustryNotEmpty));
    }
    sqlx::query("DELETE FROM schemas.list_values WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    done(tx, objects::INDUSTRY_DELETED, id).await
}

async fn archive(db: State<Db>, ctx: Context, id: Path<Uuid>) -> Result<Json<Vec<Industry>>> {
    set_archived(db, ctx, id, true).await
}

async fn restore(db: State<Db>, ctx: Context, id: Path<Uuid>) -> Result<Json<Vec<Industry>>> {
    set_archived(db, ctx, id, false).await
}

async fn set_archived(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    archived: bool,
) -> Result<Json<Vec<Industry>>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let tree = Tree::read_locked(&mut tx).await?;
    if tree.find(id)?.archived_at.is_some() == archived {
        return Ok(Json(tree.0));
    }
    sqlx::query(
        "UPDATE schemas.list_values SET archived_at = CASE WHEN $2 THEN now() END WHERE id = $1",
    )
    .bind(id)
    .bind(archived)
    .execute(tx.conn())
    .await?;
    let event = if archived {
        objects::INDUSTRY_ARCHIVED
    } else {
        objects::INDUSTRY_RESTORED
    };
    done(tx, event, id).await
}

/// Those that go away with a change of the settings.
pub fn removals(before: &SettingsState, after: &SettingsState) -> Vec<Removal> {
    let (old, new) = (values_of(before, LIST), values_of(after, LIST));
    let find = |rows: &[Value], id: &Value| rows.iter().find(|row| row["id"] == *id).cloned();
    let gone = old.iter().filter(|row| find(&new, &row["id"]).is_none());
    gone.filter_map(|row| {
        // With those it is a part of, up to one that stays.
        let mut kept = Vec::new();
        let mut next = Some(row.clone());
        while let Some(row) = next.take_if(|_| kept.len() < old.len()) {
            if find(&new, &row["id"]).is_none() {
                next = find(&old, &row["parent_id"]);
                kept.push(Kept::archived(VALUES, row));
            }
        }
        let id = quoted(row["id"].as_str()?);
        let removal = Removal::new(row, Held::Value)?
            .used(format!(
                "SELECT count(*) FROM accounts.accounts WHERE industry_id = {id}"
            ))
            .erase(format!(
                "UPDATE accounts.accounts
                 SET industry_id = NULL, version = version + 1, updated_at = now()
                 WHERE industry_id = {id};"
            ));
        Some(removal.keeping(kept))
    })
    .collect()
}
