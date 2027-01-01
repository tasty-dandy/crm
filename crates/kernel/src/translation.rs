//! Proposes names in another language, with DeepL. Only the names of what people build in the
//! modules go there, never anything of their records.
//!
//! Whoever administers the CRM gives its key, once for all the tenants. It is encrypted,
//! and no answer has it. Without a key, or when DeepL fails, names are typed by hand.

use axum::Router;
use axum::extract::State;
use axum::http::{Request, StatusCode, header};
use axum::routing::get;
use chrono::{DateTime, Utc};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::json;
use ts_rs::TS;
use uuid::Uuid;

use crate::auth::{Services, SignedIn, check_right};
use crate::culture::Language;
use crate::http::Json;
use crate::services::{Caller, Secret, ServiceFailure};
use crate::text::required;
use crate::{Context, Db, Error, Result};

/// Helps DeepL to choose among the meanings of a single word. It is not translated.
const ABOUT: &str = "Name of a field, an object or a page in a customer relationship \
                     management (CRM) software, used by salespeople.";

pub(crate) fn routes() -> Router<Services> {
    Router::new().route(
        "/translation",
        get(settings).put(give_key).delete(forget_key),
    )
}

#[derive(Serialize, TS)]
#[ts(export)]
struct TranslationSettings {
    /// When the key was given. `None` without one.
    key_at: Option<DateTime<Utc>>,
    /// What DeepL says of this key now.
    usage: Option<TranslationUsage>,
    /// Why it says nothing.
    failure: Option<ServiceFailure>,
}

/// In characters, over the current period.
#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
struct TranslationUsage {
    #[serde(rename(deserialize = "character_count"))]
    #[ts(type = "number")]
    used: u64,
    #[serde(rename(deserialize = "character_limit"))]
    #[ts(type = "number")]
    limit: u64,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct TranslationKey {
    key: String,
}

async fn known_key(db: &Db) -> Result<Option<(Secret, DateTime<Utc>)>> {
    let row: Option<(Uuid, Vec<u8>, DateTime<Utc>)> =
        sqlx::query_as("SELECT id, access_key, key_at FROM system.translation")
            .fetch_optional(db.system())
            .await?;
    let Some((id, key, at)) = row else {
        return Ok(None);
    };
    let key = Secret::new("key", &db.secret_key()?.decrypt(id, &key)?)?;
    Ok(Some((key, at)))
}

async fn settings(
    State(Services { db, oidc }): State<Services>,
    signed_in: SignedIn,
) -> Result<Json<TranslationSettings>> {
    check_right(&signed_in)?;
    let Some((key, at)) = known_key(&db).await? else {
        return Ok(Json(TranslationSettings {
            key_at: None,
            usage: None,
            failure: None,
        }));
    };
    let (usage, failure) = match usage(&oidc.caller(), &key).await {
        Ok(usage) => (Some(usage), None),
        Err(failure) => (None, Some(failure)),
    };
    Ok(Json(TranslationSettings {
        key_at: Some(at),
        usage,
        failure,
    }))
}

/// Only kept once DeepL has recognised it.
async fn give_key(
    State(Services { db, oidc }): State<Services>,
    signed_in: SignedIn,
    Json(TranslationKey { key }): Json<TranslationKey>,
) -> Result<Json<TranslationSettings>> {
    check_right(&signed_in)?;
    let key = Secret::new("key", &key)?;
    let secret_key = db.secret_key()?;
    let usage = usage(&oidc.caller(), &key).await;
    let usage = usage.map_err(|failure| Error::from(failure).on("key"))?;
    let id = Uuid::now_v7();
    let at = sqlx::query_scalar(
        "INSERT INTO system.translation (id, access_key) VALUES ($1, $2)
         ON CONFLICT (single) DO UPDATE
             SET id = excluded.id, access_key = excluded.access_key, key_at = now()
         RETURNING key_at",
    )
    .bind(id)
    .bind(secret_key.encrypt(id, key.reveal())?)
    .fetch_one(db.system())
    .await?;
    Ok(Json(TranslationSettings {
        key_at: Some(at),
        usage: Some(usage),
        failure: None,
    }))
}

async fn forget_key(
    State(Services { db, .. }): State<Services>,
    signed_in: SignedIn,
) -> Result<StatusCode> {
    check_right(&signed_in)?;
    sqlx::query("DELETE FROM system.translation")
        .execute(db.system())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// For DeepL, English is that of a country once it is what is asked.
fn target(language: Language) -> String {
    match language {
        Language::En => "EN-US".to_owned(),
        other => other.code().to_uppercase(),
    }
}

/// The address of DeepL depends on the key: those of its free plan end with `:fx`.
fn address(caller: &Caller, key: &Secret, path: &str) -> String {
    let site = match caller.translator() {
        Some(url) => url.as_str().trim_end_matches('/'),
        None if key.reveal().ends_with(":fx") => "https://api-free.deepl.com",
        None => "https://api.deepl.com",
    };
    format!("{site}/v2/{path}")
}

fn request(
    method: &str,
    address: String,
    key: &Secret,
    body: Vec<u8>,
) -> std::result::Result<Request<Vec<u8>>, ServiceFailure> {
    Request::builder()
        .method(method)
        .uri(address)
        .header(
            header::AUTHORIZATION,
            format!("DeepL-Auth-Key {}", key.reveal()),
        )
        .header(header::CONTENT_TYPE, "application/json")
        .body(body)
        // Only signs that no key has can prevent it.
        .map_err(|_| ServiceFailure::ServiceKeyRefused)
}

fn read<T: DeserializeOwned>(body: &[u8]) -> std::result::Result<T, ServiceFailure> {
    serde_json::from_slice(body).map_err(|_| ServiceFailure::ServiceUnreadable)
}

async fn usage(
    caller: &Caller,
    key: &Secret,
) -> std::result::Result<TranslationUsage, ServiceFailure> {
    let request = request("GET", address(caller, key, "usage"), key, Vec::new())?;
    read(caller.ask(request).await?.body())
}

#[derive(Deserialize)]
struct Translations {
    translations: Vec<Translation>,
}

#[derive(Deserialize)]
struct Translation {
    text: String,
}

/// The name in the language `to`, if the CRM has a key. Whoever asks has checked the right to
/// build, and has no transaction open.
pub async fn translate(
    db: &Db,
    ctx: &Context,
    caller: &Caller,
    from: Language,
    to: Language,
    name: String,
) -> Result<Option<String>> {
    let name = required("name", name)?;
    if from == to {
        return Ok(Some(name));
    }
    let Some((key, _)) = known_key(db).await? else {
        return Ok(None);
    };
    let body = json!({
        "text": [name],
        "source_lang": from.code().to_uppercase(),
        "target_lang": target(to),
        "context": ABOUT,
    });
    let body = serde_json::to_vec(&body)?;
    let request = request("POST", address(caller, &key, "translate"), &key, body)?;
    let answer = caller.call(ctx, request).await.inspect_err(|failure| {
        tracing::warn!(?failure, "a name cannot be translated");
    })?;
    let found: Translations = read(answer.body())?;
    let text = found.translations.into_iter().next().map(|one| one.text);
    // It is only proposed: what the CRM would refuse is as good as nothing.
    let text = text.and_then(|text| required("name", text).ok());
    Ok(Some(text.ok_or(ServiceFailure::ServiceUnreadable)?))
}
