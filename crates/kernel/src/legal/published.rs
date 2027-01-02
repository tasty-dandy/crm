//! What everyone reads, signed in or not, and what people accept.

use std::collections::BTreeMap;

use axum::extract::State;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::types::Json as Jsonb;
use sqlx::{PgConnection, PgExecutor};
use ts_rs::TS;
use uuid::Uuid;

use super::{LegalAction, LegalDocument};
use crate::actions::Action;
use crate::auth::{BeforeTerms, Profile, profile};
use crate::culture::Language;
use crate::http::{Json, Path, Query};
use crate::{Db, Error, Reason, Result};

/// The last version of each text. None as long as it was never published.
#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct LegalTexts {
    terms: Option<PublishedVersion>,
    notice: Option<PublishedVersion>,
}

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub(super) struct PublishedVersion {
    number: i32,
    published_at: DateTime<Utc>,
}

async fn versions(
    executor: impl PgExecutor<'_>,
    document: LegalDocument,
) -> Result<Vec<PublishedVersion>> {
    Ok(sqlx::query_as(
        "SELECT number, published_at FROM system.legal_versions
         WHERE document = $1 ORDER BY number DESC",
    )
    .bind(document)
    .fetch_all(executor)
    .await?)
}

pub(super) async fn current(State(db): State<Db>) -> Result<Json<LegalTexts>> {
    let last = async |document| {
        let versions = versions(db.system(), document).await?;
        Ok::<_, Error>(versions.into_iter().next())
    };
    Ok(Json(LegalTexts {
        terms: last(LegalDocument::Terms).await?,
        notice: last(LegalDocument::Notice).await?,
    }))
}

#[derive(Deserialize)]
pub(super) struct Wanted {
    /// The last one by default.
    version: Option<i32>,
    language: Option<Language>,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct LegalPage {
    #[serde(flatten)]
    version: PublishedVersion,
    /// That of the text: French when there is none in the language asked for.
    language: Language,
    /// Plain text. A line that starts with `#` is a title.
    body: String,
    /// All of them, the last one first.
    versions: Vec<PublishedVersion>,
}

pub(super) async fn read(
    State(db): State<Db>,
    Path(document): Path<LegalDocument>,
    Query(wanted): Query<Wanted>,
) -> Result<Json<LegalPage>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        #[sqlx(flatten)]
        version: PublishedVersion,
        texts: Jsonb<BTreeMap<Language, String>>,
    }
    let Row { version, texts } = sqlx::query_as(
        "SELECT number, published_at, texts FROM system.legal_versions
         WHERE document = $1 AND ($2::integer IS NULL OR number = $2)
         ORDER BY number DESC LIMIT 1",
    )
    .bind(document)
    .bind(wanted.version)
    .fetch_optional(db.system())
    .await?
    .ok_or(Error::NotFound)?;
    let Jsonb(mut texts) = texts;
    let (language, body) = wanted
        .language
        .and_then(|language| texts.remove_entry(&language))
        .or_else(|| texts.remove_entry(&Language::Fr))
        .ok_or_else(|| Error::Internal("a legal text has no French".to_owned()))?;
    Ok(Json(LegalPage {
        version,
        language,
        body,
        versions: versions(db.system(), document).await?,
    }))
}

/// What someone says that they accepted.
#[derive(Clone, Copy, Debug, Deserialize, TS)]
#[ts(export)]
pub(crate) struct AcceptedTerms {
    version: i32,
    /// That of the screen where they read it.
    language: Language,
}

/// How someone who gets an account accepts the terms.
pub(crate) enum Terms {
    /// With the account itself, as they said if they did.
    Now(Option<AcceptedTerms>),
    /// At their first opening: nothing could ask them before.
    AtOpening,
}

/// Writes that someone accepts the terms, which nobody replaces until the end of the
/// transaction. Without any published, there is nothing to accept.
pub(crate) async fn write_acceptance(
    conn: &mut PgConnection,
    user_id: Uuid,
    accepted: Option<AcceptedTerms>,
) -> Result<()> {
    sqlx::query("SELECT FROM system.legal_documents WHERE document = 'terms' FOR SHARE")
        .execute(&mut *conn)
        .await?;
    let last: Option<i32> = sqlx::query_scalar(
        "SELECT max(number) FROM system.legal_versions WHERE document = 'terms'",
    )
    .fetch_one(&mut *conn)
    .await?;
    let Some(last) = last else {
        return Ok(());
    };
    let accepted = accepted.ok_or_else(|| Error::invalid(Reason::TermsNotAccepted).on("terms"))?;
    if accepted.version != last {
        return Err(Error::conflict(Reason::TermsOutdated).on("terms"));
    }
    sqlx::query(
        "INSERT INTO system.legal_acceptances (user_id, number, language)
         SELECT $1, number, CASE WHEN texts ? $3 THEN $3 ELSE 'fr' END
         FROM system.legal_versions WHERE document = 'terms' AND number = $2
         ON CONFLICT DO NOTHING",
    )
    .bind(user_id)
    .bind(last)
    .bind(accepted.language.code())
    .execute(conn)
    .await?;
    Ok(())
}

/// What someone has to accept before going further.
#[derive(Serialize, TS)]
#[ts(export)]
pub(crate) struct TermsToAccept {
    #[serde(flatten)]
    version: PublishedVersion,
    /// They accepted another version before.
    again: bool,
    accept: Action<LegalAction>,
}

pub(crate) async fn terms_due(
    executor: impl PgExecutor<'_>,
    user_id: Uuid,
) -> Result<Option<TermsToAccept>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        #[sqlx(flatten)]
        version: PublishedVersion,
        again: bool,
    }
    let due: Option<Row> = sqlx::query_as(
        "SELECT number, published_at,
                EXISTS (SELECT FROM system.legal_acceptances WHERE user_id = $1) AS again
         FROM system.legal_versions
         WHERE document = 'terms' AND system.owes_terms($1)
         ORDER BY number DESC LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(executor)
    .await?;
    Ok(due.map(|Row { version, again }| TermsToAccept {
        version,
        again,
        accept: LegalAction::Accept.told(None),
    }))
}

/// Someone who already has an account accepts the terms.
pub(super) async fn accept(
    State(db): State<Db>,
    BeforeTerms(signed_in): BeforeTerms,
    Json(accepted): Json<AcceptedTerms>,
) -> Result<Json<Profile>> {
    let mut tx = db.system().begin().await?;
    write_acceptance(&mut tx, signed_in.user.id, Some(accepted)).await?;
    tx.commit().await?;
    let only = signed_in.only_tenant();
    Ok(Json(profile(&db, signed_in.user, only).await?))
}
