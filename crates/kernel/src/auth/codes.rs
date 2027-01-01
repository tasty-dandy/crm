//! The code asked besides the password, and those kept for the day the phone is lost.
//!
//! It belongs to the person, not to a tenant: the same account opens several. Someone who has
//! one gives it each time they use their password, wherever that is.

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use chrono::{DateTime, Duration, Utc};
use rand::seq::IndexedRandom;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use ts_rs::TS;
use uuid::Uuid;

use super::forgotten::close_everything;
use super::sign_in::{Services, SignedIn, User, find_by_email};
use super::sign_up::count;
use super::site::check_right;
use super::{password, totp};
use crate::culture::Language;
use crate::emails::{self, Letter, Look, Message, Outgoing, Values};
use crate::http::Json;
use crate::text::normalized_email;
use crate::{Db, Error, Reason, Result};

/// Wrong codes allowed to someone in a quarter of an hour. Few: six digits are soon guessed.
const MAX_ATTEMPTS: i32 = 5;
const BACKUP_CODES: usize = 8;
/// Without those that look like another one.
const LETTERS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

pub fn routes() -> Router<Services> {
    Router::new()
        .route("/code", get(state))
        .route("/code/prepare", post(prepare))
        .route("/code/activate", post(activate))
        .route("/code/withdraw", post(withdraw))
        .route("/codes/remove", post(remove))
}

/// What someone gave besides their password.
#[derive(Clone, Copy, Default)]
pub struct Proof {
    /// Nothing is asked to those who have no code.
    pub given: bool,
    /// How many codes are left, if one of those was used.
    pub codes_left: Option<i64>,
}

fn wrong_code() -> Error {
    Error::forbidden(Reason::WrongCode).on("code")
}

/// To call once the password is known to be right.
pub async fn check(db: &Db, user_id: Uuid, code: Option<&str>) -> Result<Proof> {
    let factor: Option<(Uuid, Vec<u8>)> =
        sqlx::query_as("SELECT id, secret FROM system.second_factors WHERE user_id = $1")
            .bind(user_id)
            .fetch_optional(db.system())
            .await?;
    let Some((id, secret)) = factor else {
        return Ok(Proof::default());
    };
    let code = code.map(typed).unwrap_or_default();
    if code.is_empty() {
        return Err(Error::forbidden(Reason::CodeExpected).on("code"));
    }
    count_attempt(db, user_id).await?;
    let proof = if is_from_phone(&code) {
        let key = db.secret_key()?.decrypt(id, &secret)?;
        let step = totp::step_of(&key, &code, Utc::now().timestamp()).ok_or_else(wrong_code)?;
        // The same one twice at once: only the first is good.
        let used = sqlx::query(
            "UPDATE system.second_factors SET last_step = $3
             WHERE user_id = $1 AND id = $2 AND last_step < $3",
        )
        .bind(user_id)
        .bind(id)
        .bind(step)
        .execute(db.system())
        .await?
        .rows_affected();
        if used == 0 {
            return Err(wrong_code());
        }
        Proof {
            given: true,
            codes_left: None,
        }
    } else {
        let hash = password::fingerprint(code, id).await?;
        let mut tx = db.system().begin().await?;
        let used =
            sqlx::query("DELETE FROM system.backup_codes WHERE user_id = $1 AND code_hash = $2")
                .bind(user_id)
                .bind(hash)
                .execute(&mut *tx)
                .await?
                .rows_affected();
        if used == 0 {
            return Err(wrong_code());
        }
        let codes_left = count_backup_codes(&mut tx, user_id).await?;
        tx.commit().await?;
        Proof {
            given: true,
            codes_left: Some(codes_left),
        }
    };
    forget_attempts(db, user_id).await?;
    Ok(proof)
}

/// Without the spaces and dashes that only help to read it.
fn typed(code: &str) -> String {
    code.chars()
        .filter(char::is_ascii_alphanumeric)
        .take(20)
        .collect::<String>()
        .to_ascii_uppercase()
}

/// The others are backup codes, which are longer.
fn is_from_phone(code: &str) -> bool {
    code.len() == 6 && code.bytes().all(|byte| byte.is_ascii_digit())
}

fn attempts_of(user_id: Uuid) -> String {
    format!("code-for:{user_id}")
}

async fn count_attempt(db: &Db, user_id: Uuid) -> Result<()> {
    count(db.system(), &attempts_of(user_id), MAX_ATTEMPTS).await
}

async fn forget_attempts(db: &Db, user_id: Uuid) -> Result<()> {
    sqlx::query("DELETE FROM system.sign_ups WHERE address = $1")
        .bind(attempts_of(user_id))
        .execute(db.system())
        .await?;
    Ok(())
}

async fn count_backup_codes(conn: &mut PgConnection, user_id: Uuid) -> Result<i64> {
    Ok(
        sqlx::query_scalar("SELECT count(*) FROM system.backup_codes WHERE user_id = $1")
            .bind(user_id)
            .fetch_one(conn)
            .await?,
    )
}

/// How the person signs in.
#[derive(Serialize, TS)]
#[ts(export)]
struct CodeState {
    /// `None` without a code.
    since: Option<DateTime<Utc>>,
    codes_left: i64,
    /// A provider opened the session: it is the one that checks who they are.
    by_provider: bool,
}

async fn state(
    State(Services { db, .. }): State<Services>,
    signed_in: SignedIn,
) -> Result<Json<CodeState>> {
    let since =
        sqlx::query_scalar("SELECT created_at FROM system.second_factors WHERE user_id = $1")
            .bind(signed_in.user.id)
            .fetch_optional(db.system())
            .await?;
    let codes_left =
        count_backup_codes(&mut *db.system().acquire().await?, signed_in.user.id).await?;
    Ok(Json(CodeState {
        since,
        codes_left,
        by_provider: signed_in.check_whole().is_err(),
    }))
}

/// Whoever finds a session left open must not change how its owner signs in.
async fn check_password(db: &Db, user: &User, given: Option<&str>) -> Result<()> {
    let given = given
        .filter(|given| !given.is_empty())
        .ok_or_else(|| Error::invalid(Reason::Required).on("password"))?;
    let stored = find_by_email(db, &user.email)
        .await?
        .and_then(|found| found.password_hash);
    password::verify(db.system(), &user.email, given, stored).await
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct CodePreparation {
    /// Only asked to those who already have a code, on another phone.
    password: Option<String>,
}

/// To give to an application, by scanning or typing it.
#[derive(Serialize, TS)]
#[ts(export)]
struct CodeKey {
    key: String,
    /// What the picture to scan says.
    address: String,
}

/// Makes a key. Nothing changes until a code proves that the phone has it.
async fn prepare(
    State(Services { db, .. }): State<Services>,
    signed_in: SignedIn,
    Json(input): Json<CodePreparation>,
) -> Result<Json<CodeKey>> {
    signed_in.check_whole()?;
    let user = &signed_in.user;
    let has_one: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT FROM system.second_factors WHERE user_id = $1)")
            .bind(user.id)
            .fetch_one(db.system())
            .await?;
    if has_one {
        check_password(&db, user, input.password.as_deref()).await?;
    }
    let (id, key) = (Uuid::now_v7(), totp::new_key());
    sqlx::query("DELETE FROM system.second_factors_to_prove WHERE expires_at <= now()")
        .execute(db.system())
        .await?;
    sqlx::query(
        "INSERT INTO system.second_factors_to_prove (user_id, id, secret, expires_at)
         VALUES ($1, $2, $3, now() + interval '30 minutes')
         ON CONFLICT (user_id) DO UPDATE
         SET id = EXCLUDED.id, secret = EXCLUDED.secret, expires_at = EXCLUDED.expires_at",
    )
    .bind(user.id)
    .bind(id)
    .bind(db.secret_key()?.encrypt(id, &key)?)
    .execute(db.system())
    .await?;
    let address = totp::address(&key, &user.email);
    Ok(Json(CodeKey { key, address }))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct CodeActivation {
    /// The one that the application shows.
    code: String,
}

/// Shown once: only what recognises them is stored.
#[derive(Serialize, TS)]
#[ts(export)]
struct BackupCodes {
    codes: Vec<String>,
}

fn new_backup_code() -> String {
    let mut rng = rand::rng();
    (0..8)
        .filter_map(|_| LETTERS.choose(&mut rng))
        .map(|letter| char::from(*letter))
        .collect()
}

async fn activate(
    State(Services { db, .. }): State<Services>,
    signed_in: SignedIn,
    Json(input): Json<CodeActivation>,
) -> Result<Json<BackupCodes>> {
    signed_in.check_whole()?;
    let user_id = signed_in.user.id;
    let (id, secret): (Uuid, Vec<u8>) = sqlx::query_as(
        "SELECT id, secret FROM system.second_factors_to_prove
         WHERE user_id = $1 AND expires_at > now()",
    )
    .bind(user_id)
    .fetch_optional(db.system())
    .await?
    .ok_or_else(|| Error::conflict(Reason::CodeKeyExpired))?;
    count_attempt(&db, user_id).await?;
    let key = db.secret_key()?.decrypt(id, &secret)?;
    let step =
        totp::step_of(&key, &typed(&input.code), Utc::now().timestamp()).ok_or_else(wrong_code)?;
    let codes: Vec<String> = (0..BACKUP_CODES).map(|_| new_backup_code()).collect();
    let mut hashes = Vec::with_capacity(codes.len());
    for code in &codes {
        hashes.push(password::fingerprint(code.clone(), id).await?);
    }

    let mut tx = db.system().begin().await?;
    // Another key may have been asked for meanwhile.
    let proved =
        sqlx::query("DELETE FROM system.second_factors_to_prove WHERE user_id = $1 AND id = $2")
            .bind(user_id)
            .bind(id)
            .execute(&mut *tx)
            .await?
            .rows_affected();
    if proved == 0 {
        return Err(Error::conflict(Reason::CodeKeyExpired));
    }
    sqlx::query("DELETE FROM system.second_factors WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO system.second_factors (user_id, id, secret, last_step)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(user_id)
    .bind(id)
    .bind(secret)
    .bind(step)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO system.backup_codes (user_id, code_hash) SELECT $1, unnest($2::text[])",
    )
    .bind(user_id)
    .bind(hashes)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE system.sessions SET code_given = true WHERE group_id = $1")
        .bind(signed_in.group_id())
        .execute(&mut *tx)
        .await?;
    // Those opened with the password alone. What a provider opened asks for no code.
    sqlx::query(
        "DELETE FROM system.sessions
         WHERE user_id = $1 AND tenant_id IS NULL AND group_id <> $2",
    )
    .bind(user_id)
    .bind(signed_in.group_id())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    forget_attempts(&db, user_id).await?;
    let codes = codes
        .iter()
        .map(|code| format!("{}-{}", &code[..4], &code[4..]))
        .collect();
    Ok(Json(BackupCodes { codes }))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct CodeWithdrawal {
    password: String,
}

/// The person does without it. A tenant that requires one will ask for another.
async fn withdraw(
    State(Services { db, .. }): State<Services>,
    signed_in: SignedIn,
    Json(input): Json<CodeWithdrawal>,
) -> Result<StatusCode> {
    signed_in.check_whole()?;
    let user = &signed_in.user;
    check_password(&db, user, Some(&input.password)).await?;
    let mut tx = db.system().begin().await?;
    forget(&mut tx, user.id).await?;
    sqlx::query("UPDATE system.sessions SET code_given = false WHERE user_id = $1")
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Returns whether there was one.
async fn forget(conn: &mut PgConnection, user_id: Uuid) -> Result<bool> {
    let forgotten = sqlx::query("DELETE FROM system.second_factors WHERE user_id = $1")
        .bind(user_id)
        .execute(conn)
        .await?
        .rows_affected();
    Ok(forgotten > 0)
}

/// Removes the code of someone who lost their phone and their backup codes, and signs them
/// out everywhere.
pub async fn remove_from(conn: &mut PgConnection, email: &str) -> Result<User> {
    let user: User = sqlx::query_as("SELECT id, email, name FROM system.users WHERE email = $1")
        .bind(normalized_email(email)?)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| Error::invalid(Reason::UnknownPerson).on("email"))?;
    if !forget(conn, user.id).await? {
        return Err(Error::invalid(Reason::NoCode).on("email"));
    }
    close_everything(conn, user.id).await?;
    Ok(user)
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct CodeRemoval {
    email: String,
    /// Of the e-mail that tells the person.
    language: Language,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct RemovedCode {
    name: String,
    /// An e-mail tells them. Otherwise, someone has to.
    told: bool,
}

/// Only for whoever administers the CRM: the same account opens several tenants, which no
/// administrator of one of them may open to someone.
async fn remove(
    State(Services { db, oidc }): State<Services>,
    signed_in: SignedIn,
    Json(input): Json<CodeRemoval>,
) -> Result<Json<RemovedCode>> {
    check_right(&signed_in)?;
    let told = emails::is_ready(&db, &oidc).await?;
    let mut tx = db.system().begin().await?;
    let user = remove_from(&mut tx, &input.email).await?;
    if let Some(origin) = oidc.general_origin().filter(|_| told) {
        let (message, language) = (Message::CodeRemoved, input.language);
        let letter = Letter::new(
            message,
            language,
            None,
            &Values::default(),
            &Look::default(),
        );
        let outgoing = Outgoing {
            tenant_id: None,
            about: None,
            message,
            language,
            to: &user.email,
            letter: &letter,
            link: &origin,
            useful_until: Utc::now() + Duration::days(7),
        };
        outgoing.queue(&db, &mut tx).await?;
    }
    tx.commit().await?;
    tracing::info!(user_id = %user.id, by = %signed_in.user.id, "code removed");
    Ok(Json(RemovedCode {
        name: user.name,
        told,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_read_however_they_are_typed() {
        assert_eq!(typed(" 482 913 "), "482913");
        assert!(is_from_phone("482913"));
        assert_eq!(typed("7kqm-2xrd"), "7KQM2XRD");
        assert!(!is_from_phone("7KQM2XRD"));
        assert!(!is_from_phone("23456789"));
        let code = new_backup_code();
        assert_eq!(code.len(), 8);
        assert!(!is_from_phone(&code));
    }
}
