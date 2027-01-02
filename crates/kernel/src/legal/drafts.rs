//! What whoever administers the CRM writes: who runs it, the drafts, and publishing them.
//! Open to them even while they have new terms to accept, so that a text can be corrected.

use std::collections::BTreeMap;

use axum::extract::State;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use sqlx::types::Json as Jsonb;
use ts_rs::TS;

use super::{LegalAction, LegalDocument, LegalVariable};
use crate::actions::Action;
use crate::auth::{BeforeTerms, check_right};
use crate::culture::Language;
use crate::http::{Json, Path};
use crate::text::{self, normalized_email, optional, paragraphs};
use crate::{Db, Error, Reason, Result};

/// Of a text, in letters.
const MAX_BODY: usize = 50_000;

/// Who runs the CRM. What is empty is still to be filled in.
#[derive(Clone, Debug, Default, Serialize, Deserialize, sqlx::FromRow, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub(super) struct LegalPublisher {
    company: Option<String>,
    address: Option<String>,
    registration: Option<String>,
    director: Option<String>,
    contact: Option<String>,
    host: Option<String>,
    host_address: Option<String>,
    data_country: Option<String>,
    jurisdiction: Option<String>,
}

impl LegalPublisher {
    fn of(&self, variable: LegalVariable) -> Option<&str> {
        match variable {
            LegalVariable::Company => &self.company,
            LegalVariable::Address => &self.address,
            LegalVariable::Registration => &self.registration,
            LegalVariable::Director => &self.director,
            LegalVariable::Contact => &self.contact,
            LegalVariable::Host => &self.host,
            LegalVariable::HostAddress => &self.host_address,
            LegalVariable::DataCountry => &self.data_country,
            LegalVariable::Jurisdiction => &self.jurisdiction,
        }
        .as_deref()
    }

    fn validated(self) -> Result<Self> {
        let contact = optional("contact", self.contact)?
            .map(|email| normalized_email(&email).map_err(|error| error.on("contact")))
            .transpose()?;
        Ok(Self {
            company: optional("company", self.company)?,
            address: optional("address", self.address)?,
            registration: optional("registration", self.registration)?,
            director: optional("director", self.director)?,
            contact,
            host: optional("host", self.host)?,
            host_address: optional("host_address", self.host_address)?,
            data_country: optional("data_country", self.data_country)?,
            jurisdiction: optional("jurisdiction", self.jurisdiction)?,
        })
    }

    async fn read(conn: &mut PgConnection) -> Result<Self> {
        Ok(sqlx::query_as(
            "SELECT company, address, registration, director, contact, host, host_address,
                    data_country, jurisdiction
             FROM system.publisher",
        )
        .fetch_one(conn)
        .await?)
    }

    fn fill(&self, text: &str) -> String {
        text::fill(text, |name| {
            let variable = LegalVariable::ALL.into_iter().find(|v| v.name() == name)?;
            self.of(variable)
        })
    }

    /// What these texts need and that nobody filled in.
    fn missing<'a>(&self, texts: impl Iterator<Item = &'a str> + Clone) -> Vec<LegalVariable> {
        let used = |variable: &LegalVariable| {
            let word = format!("{{{}}}", variable.name());
            texts.clone().any(|text| text.contains(&word))
        };
        let empty = |variable: &LegalVariable| self.of(*variable).is_none();
        LegalVariable::ALL
            .into_iter()
            .filter(|variable| empty(variable) && used(variable))
            .collect()
    }
}

type Texts = BTreeMap<Language, String>;

/// The draft in each language that has one. French always does.
async fn drafts(conn: &mut PgConnection, document: LegalDocument) -> Result<Texts> {
    let own: Vec<(String, String)> =
        sqlx::query_as("SELECT language, body FROM system.legal_drafts WHERE document = $1")
            .bind(document)
            .fetch_all(conn)
            .await?;
    let standard = Language::ALL.into_iter().filter_map(|language| {
        let text = document.standard(language)?;
        Some((language, text.to_owned()))
    });
    let own = own
        .into_iter()
        .filter_map(|(code, body)| Some((Language::coded(&code)?, body)));
    Ok(standard.chain(own).collect())
}

#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct LegalSettings {
    publisher: LegalPublisher,
    /// Used in a text, and still to be filled in.
    missing: Vec<LegalVariable>,
    save_publisher: Action<LegalAction>,
    terms: LegalSetting,
    notice: LegalSetting,
    /// How many accounts there are, to compare with those who accepted.
    #[ts(type = "number")]
    people: i64,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct LegalSetting {
    /// To tell when publishing: another one means that something changed since.
    revision: i32,
    drafts: Vec<LegalDraft>,
    /// The last one first.
    versions: Vec<LegalVersion>,
    /// Off as long as an information is missing.
    publish: Action<LegalAction>,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct LegalDraft {
    language: Language,
    /// None: this language shows the French text.
    body: Option<String>,
    /// That of the CRM, if it has one.
    standard: Option<&'static str>,
    save: Action<LegalAction>,
    /// Back to the text of the CRM, or to none.
    back: Option<Action<LegalAction>>,
}

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
struct LegalVersion {
    number: i32,
    published_at: DateTime<Utc>,
    published_by: String,
    asks: bool,
    /// How many people accepted it, or a later one. Only of the last one that asked for it.
    #[ts(type = "number | null")]
    accepted: Option<i64>,
}

async fn setting(
    conn: &mut PgConnection,
    document: LegalDocument,
    publisher: &LegalPublisher,
) -> Result<LegalSetting> {
    let revision =
        sqlx::query_scalar("SELECT revision FROM system.legal_documents WHERE document = $1")
            .bind(document)
            .fetch_one(&mut *conn)
            .await?;
    let versions = sqlx::query_as(
        "SELECT v.number, v.published_at, u.name AS published_by, v.asks,
                CASE WHEN v.number = (SELECT max(l.number) FROM system.legal_versions l
                                      WHERE l.document = v.document AND l.asks)
                     THEN (SELECT count(DISTINCT a.user_id) FROM system.legal_acceptances a
                           WHERE a.number >= v.number)
                END AS accepted
         FROM system.legal_versions v JOIN system.users u ON u.id = v.published_by
         WHERE v.document = $1 ORDER BY v.number DESC",
    )
    .bind(document)
    .fetch_all(&mut *conn)
    .await?;
    let texts = drafts(conn, document).await?;
    let refusal = refusal(publisher, &texts);
    let draft = |language: Language| {
        let body = texts.get(&language).cloned();
        let standard = document.standard(language);
        let back = match standard {
            Some(_) => Some(LegalAction::Restore),
            None => body.is_some().then_some(LegalAction::RemoveLanguage),
        };
        LegalDraft {
            language,
            body,
            standard,
            save: LegalAction::SaveDraft.told(None),
            back: back.map(|action| action.told(None)),
        }
    };
    Ok(LegalSetting {
        revision,
        drafts: Language::ALL.into_iter().map(draft).collect(),
        versions,
        publish: LegalAction::Publish.told(refusal.as_ref()),
    })
}

fn refusal(publisher: &LegalPublisher, texts: &Texts) -> Option<Error> {
    let fields = publisher.missing(texts.values().map(String::as_str));
    (!fields.is_empty()).then(|| Error::conflict(Reason::LegalInformationMissing { fields }))
}

async fn content(db: &Db) -> Result<Json<LegalSettings>> {
    let mut tx = db.system().begin().await?;
    // All of it as it was at the same moment.
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *tx)
        .await?;
    let publisher = LegalPublisher::read(&mut tx).await?;
    let terms = setting(&mut tx, LegalDocument::Terms, &publisher).await?;
    let notice = setting(&mut tx, LegalDocument::Notice, &publisher).await?;
    let people = sqlx::query_scalar("SELECT count(*) FROM system.users")
        .fetch_one(&mut *tx)
        .await?;
    let bodies = [&terms, &notice]
        .into_iter()
        .flat_map(|setting| &setting.drafts)
        .filter_map(|draft| draft.body.as_deref());
    Ok(Json(LegalSettings {
        missing: publisher.missing(bodies),
        save_publisher: LegalAction::SavePublisher.told(None),
        publisher,
        terms,
        notice,
        people,
    }))
}

pub(super) async fn settings(
    State(db): State<Db>,
    BeforeTerms(signed_in): BeforeTerms,
) -> Result<Json<LegalSettings>> {
    check_right(&signed_in)?;
    content(&db).await
}

pub(super) async fn change_publisher(
    State(db): State<Db>,
    BeforeTerms(signed_in): BeforeTerms,
    Json(input): Json<LegalPublisher>,
) -> Result<Json<LegalSettings>> {
    check_right(&signed_in)?;
    let publisher = input.validated()?;
    let mut tx = db.system().begin().await?;
    // What is placed in the texts changes with it. First, as when publishing.
    sqlx::query("UPDATE system.legal_documents SET revision = revision + 1")
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "UPDATE system.publisher
         SET company = $1, address = $2, registration = $3, director = $4, contact = $5,
             host = $6, host_address = $7, data_country = $8, jurisdiction = $9",
    )
    .bind(publisher.company)
    .bind(publisher.address)
    .bind(publisher.registration)
    .bind(publisher.director)
    .bind(publisher.contact)
    .bind(publisher.host)
    .bind(publisher.host_address)
    .bind(publisher.data_country)
    .bind(publisher.jurisdiction)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    tracing::info!(user_id = %signed_in.user.id, "publisher of the CRM changed");
    content(&db).await
}

fn changed() -> Error {
    Error::conflict(Reason::LegalTextChanged)
}

/// Holds a document until the end of the transaction. Returns its revision, now the next one.
async fn hold(conn: &mut PgConnection, document: LegalDocument) -> Result<i32> {
    Ok(sqlx::query_scalar(
        "UPDATE system.legal_documents SET revision = revision + 1
         WHERE document = $1 RETURNING revision - 1",
    )
    .bind(document)
    .fetch_one(conn)
    .await?)
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub(super) struct LegalDraftInput {
    body: String,
    /// The draft that it replaces: refused if someone else changed it meanwhile.
    before: Option<String>,
}

pub(super) async fn write(
    State(db): State<Db>,
    BeforeTerms(signed_in): BeforeTerms,
    Path((document, language)): Path<(LegalDocument, Language)>,
    Json(input): Json<LegalDraftInput>,
) -> Result<Json<LegalSettings>> {
    check_right(&signed_in)?;
    let body = paragraphs("body", &input.body, MAX_BODY)?;
    let mut tx = db.system().begin().await?;
    hold(&mut tx, document).await?;
    if drafts(&mut tx, document).await?.get(&language) != input.before.as_ref() {
        return Err(changed());
    }
    // The text of the CRM is not a change: it follows that of its next versions.
    if document.standard(language) == Some(&*body) {
        remove(&mut tx, document, language).await?;
    } else {
        sqlx::query(
            "INSERT INTO system.legal_drafts (document, language, body) VALUES ($1, $2, $3)
             ON CONFLICT (document, language) DO UPDATE SET body = excluded.body",
        )
        .bind(document)
        .bind(language.code())
        .bind(body)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    content(&db).await
}

async fn remove(
    conn: &mut PgConnection,
    document: LegalDocument,
    language: Language,
) -> Result<()> {
    sqlx::query("DELETE FROM system.legal_drafts WHERE document = $1 AND language = $2")
        .bind(document)
        .bind(language.code())
        .execute(conn)
        .await?;
    Ok(())
}

/// The text of the CRM again, or none in the languages where it has none.
pub(super) async fn back(
    State(db): State<Db>,
    BeforeTerms(signed_in): BeforeTerms,
    Path((document, language)): Path<(LegalDocument, Language)>,
) -> Result<Json<LegalSettings>> {
    check_right(&signed_in)?;
    let mut tx = db.system().begin().await?;
    hold(&mut tx, document).await?;
    remove(&mut tx, document, language).await?;
    tx.commit().await?;
    content(&db).await
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub(super) struct LegalPublication {
    /// That of the draft that the person saw.
    revision: i32,
    /// Whether everyone has to accept it. The first terms always ask; the notice never does.
    asks: bool,
}

pub(super) async fn publish(
    State(db): State<Db>,
    BeforeTerms(signed_in): BeforeTerms,
    Path(document): Path<LegalDocument>,
    Json(input): Json<LegalPublication>,
) -> Result<Json<LegalSettings>> {
    check_right(&signed_in)?;
    let mut tx = db.system().begin().await?;
    // Held: another one waits, then sees that its revision is the one before.
    if hold(&mut tx, document).await? != input.revision {
        return Err(changed());
    }
    let publisher = LegalPublisher::read(&mut tx).await?;
    let drafts = drafts(&mut tx, document).await?;
    if let Some(refusal) = refusal(&publisher, &drafts) {
        return Err(refusal);
    }
    let texts: Texts = drafts
        .into_iter()
        .map(|(language, body)| (language, publisher.fill(&body)))
        .collect();
    let number: i32 = sqlx::query_scalar(
        "INSERT INTO system.legal_versions (document, number, asks, texts, published_by)
         SELECT $1, n.number, $1 = 'terms' AND ($2 OR n.number = 1), $3, $4
         FROM (SELECT COALESCE(max(number), 0) + 1 AS number
               FROM system.legal_versions WHERE document = $1) n
         RETURNING number",
    )
    .bind(document)
    .bind(input.asks)
    .bind(Jsonb(texts))
    .bind(signed_in.user.id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    tracing::info!(?document, number, user_id = %signed_in.user.id, "legal text published");
    content(&db).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn publisher() -> LegalPublisher {
        LegalPublisher {
            company: Some("Norélia {host}".to_owned()),
            address: Some("1 rue du Port".to_owned()),
            ..LegalPublisher::default()
        }
    }

    #[test]
    fn the_texts_of_the_crm_only_name_what_can_be_filled_in() {
        for document in [LegalDocument::Terms, LegalDocument::Notice] {
            let text = document.standard(Language::Fr).unwrap();
            let all = text::fill(text, |name| {
                LegalVariable::ALL
                    .iter()
                    .any(|variable| variable.name() == name)
                    .then_some("x")
            });
            assert!(!all.contains(['{', '}']), "{document:?}");
            for other in Language::ALL.into_iter().skip(1) {
                assert_eq!(document.standard(other), None);
            }
        }
    }

    #[test]
    fn variables_are_called_the_same_everywhere() {
        let fields = serde_json::to_value(LegalPublisher::default()).unwrap();
        for variable in LegalVariable::ALL {
            assert_eq!(serde_json::to_value(variable).unwrap(), variable.name());
            assert!(fields.get(variable.name()).is_some());
        }
        assert_eq!(fields.as_object().unwrap().len(), LegalVariable::ALL.len());
    }

    #[test]
    fn a_text_is_filled_in_once() {
        let text = "{company}, {address}. {unknown} {";
        assert_eq!(
            publisher().fill(text),
            "Norélia {host}, 1 rue du Port. {unknown} {"
        );
    }

    #[test]
    fn only_what_is_used_is_missing() {
        let texts = ["{company} {contact}", "{host} {contact}"];
        assert_eq!(
            publisher().missing(texts.into_iter()),
            [LegalVariable::Contact, LegalVariable::Host]
        );
    }
}
