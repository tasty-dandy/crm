//! The norms of the texts, those of the CRM and those that each tenant writes.
//! They are checked in [`rules`](crate::rules).

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use crm_kernel::culture::{self, Labels, Language};
use crm_kernel::http::{Json, Path};
use crm_kernel::text::required;
use crm_kernel::uses::{self, Setting};
use crm_kernel::{
    Context, Db, Error, Kept, Permission, Reason as Common, Result, SettingsState, TenantTx, events,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::types::Json as Jsonb;
use ts_rs::TS;
use uuid::Uuid;

use crate::model::is_key;
use crate::rules::{self, Norm};
use crate::{Reason, WRITE, objects, store};

/// Full name of the table.
pub const NORMS: &str = "schemas.norms";

/// Of an expression.
const MAX_LENGTH: usize = 500;

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/", get(all).post(add))
        .route("/try", post(attempt))
        .route("/{key}", put(update).delete(remove))
}

/// Those with these keys.
pub async fn find(tx: &mut TenantTx, keys: &[String]) -> Result<Vec<Norm>> {
    Ok(
        sqlx::query_as("SELECT * FROM schemas.norms WHERE key = ANY ($1)")
            .bind(keys)
            .fetch_all(tx.conn())
            .await?,
    )
}

/// Kind of a norm among the settings that others use.
pub const NORM: &str = "norm";

/// Checks that a property can have this norm.
pub async fn check(tx: &mut TenantTx, key: Option<&str>) -> Result<()> {
    let Some(key) = key else { return Ok(()) };
    if find(tx, &[key.to_owned()]).await?.is_empty() {
        return Err(Error::invalid(Reason::UnknownNorm).on("norm"));
    }
    Ok(())
}

/// The norm with this key, if it goes away: what has it needs it to stay.
pub fn kept(key: &Value, before: &SettingsState, after: &SettingsState) -> Option<Kept> {
    let find = |state: &'_ SettingsState| {
        let mut norms = state.get(NORMS).into_iter().flatten();
        norms.find(|row| row["key"] == *key).cloned()
    };
    let norm = find(before).filter(|_| find(after).is_none())?;
    Some(Kept::as_it_was(NORMS, norm))
}

/// Forms show the example of the norms: every member sees them.
async fn all(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Norm>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let norms = sqlx::query_as("SELECT * FROM schemas.norms ORDER BY module NULLS LAST, key")
        .fetch_all(tx.conn())
        .await?;
    Ok(Json(norms))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct NormInput {
    /// Made from its name by default.
    #[ts(optional)]
    key: Option<String>,
    labels: Labels,
    /// A regular expression for the whole value.
    pattern: String,
    /// A value that respects it.
    example: String,
    /// Shown when a value is refused.
    messages: Labels,
}

/// What may change once it exists: its key may not.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct NormUpdate {
    labels: Labels,
    pattern: String,
    example: String,
    messages: Labels,
}

impl NormUpdate {
    fn validated(self, reference: Language) -> Result<Self> {
        let labels = self.labels.validated("labels", reference)?;
        let pattern = checked_pattern(&self.pattern)?;
        let example = required("example", self.example)?;
        let accepted = rules::accepts(&pattern, &example);
        if !accepted.map_err(|reason| Error::invalid(reason).on("pattern"))? {
            return Err(Error::invalid(Reason::ExampleRefused).on("example"));
        }
        let messages = self.messages.validated("messages", reference)?;
        Ok(Self {
            labels,
            pattern,
            example,
            messages,
        })
    }
}

fn checked_pattern(pattern: &str) -> Result<String> {
    // No value starts or ends with a space.
    let pattern = pattern.trim();
    let refused = |reason: Common| Err(Error::invalid(reason).on("pattern"));
    if pattern.is_empty() {
        return refused(Common::Required);
    }
    if pattern.chars().count() > MAX_LENGTH {
        return refused(Common::TooLong { max: MAX_LENGTH });
    }
    if pattern.chars().any(char::is_control) {
        return refused(Common::ForbiddenCharacter);
    }
    Ok(pattern.to_owned())
}

async fn add(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<NormInput>,
) -> Result<(StatusCode, Json<Norm>)> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let language = culture::reference(&mut tx).await?.language();
    let key = input.key;
    let input = NormUpdate {
        labels: input.labels,
        pattern: input.pattern,
        example: input.example,
        messages: input.messages,
    };
    let input = input.validated(language)?;
    // Their names and their keys are looked at one after the other.
    store::lock_structure(&mut tx).await?;
    check_labels(&mut tx, &input.labels, None).await?;
    if let Some(key) = &key {
        if !is_key(key) {
            return Err(Error::invalid(Reason::ValueKeyFormat).on("key"));
        }
        if !find(&mut tx, std::slice::from_ref(key)).await?.is_empty() {
            let key = key.clone();
            return Err(Error::conflict(Reason::KeyTaken { key }).on("key"));
        }
    }
    let norm: Norm = sqlx::query_as(
        "INSERT INTO schemas.norms (id, key, labels, pattern, example, messages)
         VALUES ($1, COALESCE($2, schemas.new_norm_key($3)), $4, $5, $6, $7) RETURNING *",
    )
    .bind(Uuid::now_v7())
    .bind(key)
    .bind(input.labels.get(language))
    .bind(Jsonb(&input.labels))
    .bind(input.pattern)
    .bind(input.example)
    .bind(Jsonb(input.messages))
    .fetch_one(tx.conn())
    .await?;
    events::record(&mut tx, objects::NORM_CREATED, norm.id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(norm)))
}

/// One that the tenant made, until the end of the transaction.
async fn own(tx: &mut TenantTx, key: &str) -> Result<Norm> {
    let query = "SELECT * FROM schemas.norms WHERE key = $1 AND module IS NULL FOR UPDATE";
    let norm = sqlx::query_as(query).bind(key).fetch_optional(tx.conn());
    norm.await?.ok_or(Error::NotFound)
}

async fn update(
    State(db): State<Db>,
    ctx: Context,
    Path(key): Path<String>,
    Json(input): Json<NormUpdate>,
) -> Result<Json<Norm>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let language = culture::reference(&mut tx).await?.language();
    let input = input.validated(language)?;
    store::lock_structure(&mut tx).await?;
    let before = own(&mut tx, &key).await?;
    // One named before the CRM had the same norm can still be changed.
    let changed = input.labels.changed_from(&before.labels);
    check_labels(&mut tx, &changed, Some(&key)).await?;
    let norm = sqlx::query_as(
        "UPDATE schemas.norms SET labels = $2, pattern = $3, example = $4, messages = $5
         WHERE id = $1 RETURNING *",
    )
    .bind(before.id)
    .bind(Jsonb(input.labels))
    .bind(input.pattern)
    .bind(input.example)
    .bind(Jsonb(input.messages))
    .fetch_one(tx.conn())
    .await?;
    events::record(&mut tx, objects::NORM_UPDATED, before.id).await?;
    tx.commit().await?;
    Ok(Json(norm))
}

/// Deletes a norm of the tenant, unless a property has it, archived or in a
/// group, or something of another module.
async fn remove(State(db): State<Db>, ctx: Context, Path(key): Path<String>) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    // Nobody gives it to a property meanwhile.
    store::lock_structure(&mut tx).await?;
    let norm = own(&mut tx, &key).await?;
    let used: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT FROM schemas.fields WHERE norm = $1)")
            .bind(&key)
            .fetch_one(tx.conn())
            .await?;
    if used {
        return Err(Error::conflict(Reason::NormUsed));
    }
    let setting = Setting {
        kind: NORM,
        within: "",
        key: &key,
    };
    uses::check_none(&mut tx, setting).await?;
    sqlx::query("DELETE FROM schemas.norms WHERE id = $1")
        .bind(norm.id)
        .execute(tx.conn())
        .await?;
    events::record(&mut tx, objects::NORM_DELETED, norm.id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Two norms never have the same name, in the same language.
async fn check_labels(tx: &mut TenantTx, labels: &Labels, except: Option<&str>) -> Result<()> {
    let taken: Option<(String, String)> = sqlx::query_as(
        "SELECT language, theirs.value
         FROM schemas.norms, jsonb_each_text(labels) theirs (language, value)
         JOIN jsonb_each_text($1) ours (language, value) USING (language)
         WHERE key IS DISTINCT FROM $2
             AND schemas.plain_label(theirs.value) = schemas.plain_label(ours.value)
         LIMIT 1",
    )
    .bind(Jsonb(labels))
    .bind(except)
    .fetch_optional(tx.conn())
    .await?;
    match taken {
        None => Ok(()),
        Some((language, name)) => {
            let error = Error::conflict(Reason::NormExists { name });
            Err(error.on(format!("labels.{language}")))
        }
    }
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct NormTry {
    /// Key of a norm.
    #[ts(optional)]
    norm: Option<String>,
    /// Or an expression, saved or not.
    #[ts(optional)]
    pattern: Option<String>,
    value: String,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct NormTried {
    accepted: bool,
}

/// Whether a form would accept a value.
async fn attempt(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<NormTry>,
) -> Result<Json<NormTried>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let accepted = match (input.norm, input.pattern) {
        (Some(key), None) => {
            let norms = find(&mut tx, &[key]).await?;
            let norm = norms.first().ok_or(Error::NotFound)?;
            norm.check(&input.value).is_some()
        }
        (None, Some(pattern)) => rules::accepts(&checked_pattern(&pattern)?, &input.value)
            .map_err(|reason| Error::invalid(reason).on("pattern"))?,
        _ => return Err(Error::invalid(Common::Required).on("pattern")),
    };
    Ok(Json(NormTried { accepted }))
}
