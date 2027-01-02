//! The registries, for whoever administers the CRM. Nothing here gives a key back.

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use ts_rs::TS;
use uuid::Uuid;

use super::{Access, Address, RegistryUse, check, known, uses};
use crate::auth::{Services, SignedIn, check_right};
use crate::http::{Json, Path};
use crate::services::Secret;
use crate::text::required;
use crate::{Db, Error, Reason, Result};

/// The last changes that a page shows.
const MAX_CHANGES: i64 = 50;

pub(crate) fn routes() -> Router<Services> {
    Router::new()
        .route("/registries", get(list).post(add))
        .route("/registries/test", post(test))
        .route("/registries/{id}", get(read).put(update).delete(remove))
}

/// A registry, for whoever administers the CRM.
#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
struct AllowedRegistry {
    id: Uuid,
    name: String,
    address: String,
    /// `None` when anyone can read it.
    username: Option<String>,
    key_at: Option<DateTime<Utc>>,
    /// How many services use it, in all the companies.
    #[sqlx(skip)]
    uses: usize,
}

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
struct RegistryChange {
    at: DateTime<Utc>,
    by: String,
    /// `added`, `changed` or `removed`.
    #[ts(type = "\"added\" | \"changed\" | \"removed\"")]
    change: String,
    name: String,
    address: String,
    /// What was changed: `name`, `address`, `access`.
    #[ts(type = "Array<\"name\" | \"address\" | \"access\">")]
    what: Vec<String>,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct AllowedRegistries {
    registries: Vec<AllowedRegistry>,
    /// Companies whose database does not answer: what they use is not counted.
    silent: usize,
    /// The newest first.
    changes: Vec<RegistryChange>,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct RegistryContent {
    registry: AllowedRegistry,
    uses: Vec<RegistryUse>,
    silent: usize,
    changes: Vec<RegistryChange>,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct RegistryAccess {
    username: String,
    /// `None` keeps the one that is there, for the same address.
    key: Option<String>,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct RegistryInput {
    name: String,
    address: String,
    /// `None` when anyone can read it.
    access: Option<RegistryAccess>,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct RegistryTest {
    /// The registry whose key is used again, if none is typed.
    id: Option<Uuid>,
    address: String,
    access: Option<RegistryAccess>,
}

async fn rows(db: &Db, id: Option<Uuid>) -> Result<Vec<AllowedRegistry>> {
    Ok(sqlx::query_as(
        "SELECT id, name, address, username, key_at FROM system.registries
         WHERE $1 IS NULL OR id = $1 ORDER BY lower(name)",
    )
    .bind(id)
    .fetch_all(db.system())
    .await?)
}

async fn changes(db: &Db, id: Option<Uuid>) -> Result<Vec<RegistryChange>> {
    Ok(sqlx::query_as(
        "SELECT c.at, COALESCE(u.name, '') AS by, c.change, c.name, c.address, c.what
         FROM system.registry_changes c LEFT JOIN system.users u ON u.id = c.user_id
         WHERE $1 IS NULL OR c.registry_id = $1 ORDER BY c.id DESC LIMIT $2",
    )
    .bind(id)
    .bind(MAX_CHANGES)
    .fetch_all(db.system())
    .await?)
}

async fn list(State(db): State<Db>, signed_in: SignedIn) -> Result<Json<AllowedRegistries>> {
    check_right(&signed_in)?;
    let mut registries = rows(&db, None).await?;
    // Nobody is asked what they use of nothing.
    let (used, silent) = match registries.is_empty() {
        true => (Vec::new(), 0),
        false => uses(&db).await?,
    };
    for registry in &mut registries {
        registry.uses = used
            .iter()
            .filter(|one| one.registry == registry.address)
            .count();
    }
    Ok(Json(AllowedRegistries {
        registries,
        silent,
        changes: changes(&db, None).await?,
    }))
}

async fn read(
    State(db): State<Db>,
    signed_in: SignedIn,
    Path(id): Path<Uuid>,
) -> Result<Json<RegistryContent>> {
    check_right(&signed_in)?;
    Ok(Json(content(&db, id).await?))
}

async fn content(db: &Db, id: Uuid) -> Result<RegistryContent> {
    let mut registry = rows(db, Some(id)).await?.pop().ok_or(Error::NotFound)?;
    let (mut uses, silent) = uses(db).await?;
    uses.retain(|one| one.registry == registry.address);
    registry.uses = uses.len();
    Ok(RegistryContent {
        registry,
        uses,
        silent,
        changes: changes(db, Some(id)).await?,
    })
}

/// What was typed, with the key that is there if none was.
async fn typed(
    db: &Db,
    id: Option<Uuid>,
    address: String,
    access: Option<RegistryAccess>,
) -> Result<(Address, Option<Access>)> {
    let address = Address::read(address)?;
    let Some(RegistryAccess { username, key }) = access else {
        return Ok((address, None));
    };
    let username = required("username", username)?;
    // Told now rather than once everything is filled.
    db.secret_key()?;
    let key = match (key, id) {
        (Some(key), _) => Secret::new("key", &key)?,
        (None, Some(id)) => {
            let (former, access) = known(db, id).await?.ok_or(Error::NotFound)?;
            // The key is not sent to another address than its own.
            let same = access.filter(|_| former.host() == address.host());
            let kept = same.ok_or_else(|| Error::invalid(Reason::Required).on("key"))?;
            kept.key
        }
        (None, None) => return Err(Error::invalid(Reason::Required).on("key")),
    };
    Ok((address, Some(Access { username, key })))
}

async fn test(
    State(Services { db, oidc }): State<Services>,
    signed_in: SignedIn,
    Json(input): Json<RegistryTest>,
) -> Result<StatusCode> {
    check_right(&signed_in)?;
    let (address, access) = typed(&db, input.id, input.address, input.access).await?;
    check(oidc.caller().registry_http()?, &address, access.as_ref()).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Keeps the trace of a change, in the same transaction.
async fn note(
    tx: &mut PgConnection,
    signed_in: &SignedIn,
    id: Uuid,
    change: &str,
    (name, address): (&str, &str),
    what: &[&str],
) -> Result<()> {
    sqlx::query(
        "INSERT INTO system.registry_changes (registry_id, user_id, change, name, address, what)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id)
    .bind(signed_in.user.id)
    .bind(change)
    .bind(name)
    .bind(address)
    .bind(what)
    .execute(tx)
    .await?;
    Ok(())
}

async fn add(
    State(Services { db, oidc }): State<Services>,
    signed_in: SignedIn,
    Json(input): Json<RegistryInput>,
) -> Result<(StatusCode, Json<RegistryContent>)> {
    check_right(&signed_in)?;
    let name = required("name", input.name)?;
    let (address, access) = typed(&db, None, input.address, input.access).await?;
    check(oidc.caller().registry_http()?, &address, access.as_ref()).await?;
    let id = Uuid::now_v7();
    let (username, key) = sealed(&db, id, access)?;
    let mut tx = db.system().begin().await?;
    let added = sqlx::query(
        "INSERT INTO system.registries (id, name, address, username, access_key, key_at)
         VALUES ($1, $2, $3, $4, $5, CASE WHEN $5 IS NOT NULL THEN now() END)",
    )
    .bind(id)
    .bind(&name)
    .bind(address.as_str())
    .bind(username)
    .bind(key)
    .execute(&mut *tx)
    .await;
    if let Err(error) = added {
        tx.rollback().await?;
        return Err(taken(&db, error, &address).await);
    }
    let about = (name.as_str(), address.as_str());
    note(&mut tx, &signed_in, id, "added", about, &[]).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(content(&db, id).await?)))
}

fn sealed(db: &Db, id: Uuid, access: Option<Access>) -> Result<(Option<String>, Option<Vec<u8>>)> {
    let Some(Access { username, key }) = access else {
        return Ok((None, None));
    };
    Ok((
        Some(username),
        Some(db.secret_key()?.encrypt(id, key.reveal())?),
    ))
}

async fn update(
    State(Services { db, oidc }): State<Services>,
    signed_in: SignedIn,
    Path(id): Path<Uuid>,
    Json(input): Json<RegistryInput>,
) -> Result<Json<RegistryContent>> {
    check_right(&signed_in)?;
    let name = required("name", input.name)?;
    let former = rows(&db, Some(id)).await?.pop().ok_or(Error::NotFound)?;
    let new_key = input
        .access
        .as_ref()
        .is_some_and(|access| access.key.is_some());
    let (address, access) = typed(&db, Some(id), input.address, input.access).await?;
    let new_access = new_key || former.username != access.as_ref().map(|a| a.username.clone());
    let moved = former.address != address.as_str();
    if moved {
        // What they took from there would not be there any more.
        check_unused(&db, &former.address).await?;
    }
    if moved || new_access {
        check(oidc.caller().registry_http()?, &address, access.as_ref()).await?;
    }
    let what: Vec<_> = [
        ("name", former.name != name),
        ("address", moved),
        ("access", new_access),
    ]
    .into_iter()
    .filter_map(|(what, changed)| changed.then_some(what))
    .collect();
    if !what.is_empty() {
        let (username, key) = sealed(&db, id, access)?;
        let mut tx = db.system().begin().await?;
        let changed = sqlx::query(
            "UPDATE system.registries
             SET name = $2, address = $3, username = $4, access_key = $5,
                 key_at = CASE WHEN $5 IS NULL THEN NULL WHEN $6 THEN now() ELSE key_at END
             WHERE id = $1",
        )
        .bind(id)
        .bind(&name)
        .bind(address.as_str())
        .bind(username)
        .bind(key)
        .bind(new_key)
        .execute(&mut *tx)
        .await;
        match changed {
            Ok(changed) if changed.rows_affected() == 0 => return Err(Error::NotFound),
            Ok(_) => {}
            Err(error) => {
                tx.rollback().await?;
                return Err(taken(&db, error, &address).await);
            }
        }
        let about = (name.as_str(), address.as_str());
        note(&mut tx, &signed_in, id, "changed", about, &what).await?;
        tx.commit().await?;
    }
    Ok(Json(content(&db, id).await?))
}

/// The services that are there go on without it, but nobody could look after them any more.
async fn check_unused(db: &Db, address: &str) -> Result<()> {
    let (uses, silent) = uses(db).await?;
    let count = uses.iter().filter(|one| one.registry == address).count();
    if count > 0 {
        return Err(Error::conflict(Reason::RegistryInUse { count }));
    }
    if silent > 0 {
        return Err(Error::conflict(Reason::RegistryUsesUnknown {
            count: silent,
        }));
    }
    Ok(())
}

async fn remove(
    State(db): State<Db>,
    signed_in: SignedIn,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    check_right(&signed_in)?;
    let known = rows(&db, Some(id)).await?.pop().ok_or(Error::NotFound)?;
    check_unused(&db, &known.address).await?;
    let mut tx = db.system().begin().await?;
    let gone: Option<(String, String)> =
        sqlx::query_as("DELETE FROM system.registries WHERE id = $1 RETURNING name, address")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    let (name, address) = gone.ok_or(Error::NotFound)?;
    note(&mut tx, &signed_in, id, "removed", (&name, &address), &[]).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The name, or the address: `name` then tells which registry has it.
async fn taken(db: &Db, error: sqlx::Error, address: &Address) -> Error {
    let Some(found) = error
        .as_database_error()
        .filter(|e| e.is_unique_violation())
    else {
        return error.into();
    };
    if found.constraint() != Some("registries_address_key") {
        return Error::conflict(Reason::RegistryNameTaken).on("name");
    }
    let name = sqlx::query_scalar("SELECT name FROM system.registries WHERE address = $1")
        .bind(address.as_str())
        .fetch_one(db.system())
        .await;
    match name {
        Ok(name) => Error::conflict(Reason::RegistryExists { name }).on("address"),
        Err(error) => error.into(),
    }
}
