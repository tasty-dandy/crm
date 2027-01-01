//! The connections that read the data for reports. They present their key as any other, or
//! as the password of a « Basic » identification: some programs know nothing else. What they
//! read is copied elsewhere and stays there, so none of them lasts.

use std::borrow::Cow;

use axum::extract::Request;
use axum::http::HeaderMap;
use axum::http::header::{AUTHORIZATION, HOST};
use axum::http::uri::Authority;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use ts_rs::TS;
use uuid::Uuid;

use super::access::bearer;
use super::connections::{TODAY, is_program, state};
use super::{Context, Permission};
use crate::{Error, Reason, Result, TenantTx};

/// Lets a program read what the administrators expose.
pub const READ_FOR_REPORTS: Permission = Permission::new("feed.read");

/// Where it reads it, under `/api`.
pub(super) const FOR_REPORTS: &str = "/v1/data";

pub(super) fn is_for_reports(path: &str) -> bool {
    let rest = path.strip_prefix(FOR_REPORTS);
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// What is presented there. A password opens nothing unless it is a key: that of a person
/// must never be tried here.
pub(super) fn presented(headers: &HeaderMap) -> Result<Cow<'_, str>> {
    let basic = headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split_once(' '))
        .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("basic"));
    let Some((_, encoded)) = basic else {
        return bearer(headers).map(Cow::Borrowed);
    };
    let decoded = STANDARD.decode(encoded.trim()).ok();
    decoded
        .and_then(|decoded| String::from_utf8(decoded).ok())
        .and_then(|pair| Some(pair.split_once(':')?.1.to_owned()))
        .filter(|password| is_program(password))
        .map(Cow::Owned)
        .ok_or(Error::Unauthorized)
}

/// The address that the program called, without its path: what it reads next is told under
/// the same one.
#[derive(Clone, Debug)]
pub struct CalledAt(pub String);

impl CalledAt {
    /// `general` is the address of the CRM, whose scheme is that of all the others.
    pub(super) fn read(general: Option<String>, request: &Request) -> Self {
        let host = request
            .headers()
            .get(HOST)
            .and_then(|host| host.to_str().ok());
        let host = host.or(request.uri().authority().map(Authority::as_str));
        let Some(host) = host else {
            return Self(general.unwrap_or_default());
        };
        let scheme = match &general {
            Some(general) if general.starts_with("http:") => "http",
            Some(_) => "https",
            // On the machine of whoever works on the CRM.
            None => "http",
        };
        Self(format!("{scheme}://{host}"))
    }
}

/// Whether a connection `c` lasts no longer than it may to read them: a year.
fn is_short() -> &'static str {
    "COALESCE(c.last_day <= (c.created_at AT TIME ZONE
                (SELECT timezone FROM kernel.settings) + interval '1 year')::date, false)"
}

/// The last day that a key made today can have.
async fn latest(tx: &mut TenantTx) -> Result<NaiveDate> {
    let query = format!("SELECT ({TODAY} + interval '1 year')::date");
    Ok(sqlx::query_scalar(sqlx::AssertSqlSafe(query))
        .fetch_one(tx.conn())
        .await?)
}

/// Refuses a new key that would last longer than it may, if its access profile reads them.
pub(super) async fn check_new(
    tx: &mut TenantTx,
    profile: Uuid,
    last_day: Option<NaiveDate>,
) -> Result<()> {
    let reads: bool = sqlx::query_scalar(
        "SELECT $2 = ANY (permissions) FROM kernel.access_profiles WHERE id = $1",
    )
    .bind(profile)
    .bind(READ_FOR_REPORTS.name())
    .fetch_one(tx.conn())
    .await?;
    let latest = latest(tx).await?;
    if reads && last_day.is_none_or(|day| day > latest) {
        return Err(Error::invalid(Reason::ReportsForAYear { latest }).on("end"));
    }
    Ok(())
}

/// Names of the keys of a person that last too long to read them, by access profile,
/// whether these let them or not.
pub(super) async fn too_long(tx: &mut TenantTx, person: Uuid) -> Result<Vec<(Uuid, String)>> {
    let query = format!(
        "SELECT c.access_profile_id, c.name FROM kernel.connections c
         WHERE c.user_id = $1 AND c.access_profile_id IS NOT NULL AND c.kind = 'key'
           AND {} IN ('active', 'suspended') AND NOT {}
         ORDER BY lower(c.name), c.id",
        state(),
        is_short(),
    );
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(person)
        .fetch_all(tx.conn())
        .await?)
}

/// Refuses whoever is not a connection that may read them now. An access profile can have
/// gained the right after the key was made.
pub async fn check_reader(tx: &mut TenantTx) -> Result<()> {
    let ctx: Context = tx.context().clone();
    let connection = ctx
        .connection
        .ok_or_else(|| Error::forbidden(Reason::ReportsNeedKey))?;
    ctx.require(READ_FOR_REPORTS)?;
    let query = format!(
        "SELECT {} FROM kernel.connections c WHERE c.id = $1",
        is_short()
    );
    let short: Option<bool> = sqlx::query_scalar(sqlx::AssertSqlSafe(query))
        .bind(connection)
        .fetch_optional(tx.conn())
        .await?;
    if short != Some(true) {
        let latest = latest(tx).await?;
        return Err(Error::forbidden(Reason::ReportsForAYear { latest }));
    }
    Ok(())
}

/// A key whose access profile lets it read them.
#[derive(Clone, Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export, rename = "ReportReader")]
pub struct Reader {
    id: Uuid,
    pub name: String,
    /// Name of the person.
    pub owner: String,
    last_day: Option<NaiveDate>,
    /// How many days are left after today.
    days_left: Option<i32>,
    last_used_at: Option<DateTime<Utc>>,
    /// It lasts more than a year: it is refused.
    too_long: bool,
    /// Its owner may not have one any more: it waits.
    suspended: bool,
}

/// Those that still work, or would if their owner could have one.
pub async fn readers(tx: &mut TenantTx) -> Result<Vec<Reader>> {
    let query = format!(
        "SELECT * FROM (
             SELECT c.id, c.name, o.name AS owner, c.last_day, c.last_day - {TODAY} AS days_left,
                    u.last_at AS last_used_at, NOT {} AS too_long, {} AS state,
                    NOT (r.is_admin OR $1 = ANY (r.permissions)) AS unable
             FROM kernel.connections c
                  JOIN kernel.access_profiles a ON a.id = c.access_profile_id
                  JOIN kernel.members o ON o.user_id = c.user_id
                  JOIN kernel.profiles p ON p.id = o.profile_id
                  JOIN kernel.roles r ON r.id = p.role_id
                  LEFT JOIN kernel.connection_uses u ON u.connection_id = c.id
             WHERE c.kind = 'key' AND $1 = ANY (a.permissions)
         ) readers, LATERAL (SELECT state = 'suspended' OR unable AS suspended) s
         WHERE state IN ('active', 'suspended') ORDER BY lower(name), id",
        is_short(),
        state(),
    );
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(READ_FOR_REPORTS.name())
        .fetch_all(tx.conn())
        .await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn sent(value: &str) -> Result<String> {
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, HeaderValue::from_str(value).unwrap());
        presented(&headers).map(Cow::into_owned)
    }

    #[test]
    fn a_key_is_a_token_or_a_password_and_no_other_password_is_tried() {
        let key = "crmkey_0123";
        assert_eq!(sent(&format!("Bearer {key}")).unwrap(), key);
        for name in ["", "norelia", "é"] {
            let pair = STANDARD.encode(format!("{name}:{key}"));
            assert_eq!(sent(&format!("Basic {pair}")).unwrap(), key);
        }
        for refused in ["norelia:secret", "norelia", "norelia:ses_01"] {
            assert!(sent(&format!("Basic {}", STANDARD.encode(refused))).is_err());
        }
        assert!(sent("Basic ***").is_err() && presented(&HeaderMap::new()).is_err());
    }

    #[test]
    fn only_their_address_is_theirs() {
        assert!(is_for_reports("/v1/data") && is_for_reports("/v1/data/$metadata"));
        assert!(!is_for_reports("/v1/database") && !is_for_reports("/v1/views"));
    }
}
