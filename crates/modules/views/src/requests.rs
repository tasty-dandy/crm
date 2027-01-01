//! The numbers that programs give to what they ask for, so that nothing is done twice
//! when they do not know whether it went through.

use crm_kernel::deeds::Done;
use crm_kernel::{Context, Result, TenantTx};
use serde_json::Value;
use uuid::Uuid;

use crate::reason;

/// What a description gives to send back with the values: a number, and the version of the
/// record that was described, when it matters. Programs only copy it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    pub id: Uuid,
    pub version: Option<i32>,
}

impl Request {
    pub fn new(version: Option<i32>) -> Self {
        Self {
            id: Uuid::now_v7(),
            version,
        }
    }

    pub fn read(text: &str) -> Result<Self> {
        let (id, version) = match text.split_once('.') {
            Some((id, version)) => (id, Some(version)),
            None => (text, None),
        };
        let id = id.parse().map_err(|_| reason::unknown_request(text))?;
        let version = version.map(str::parse).transpose();
        let version = version.map_err(|_| reason::unknown_request(text))?;
        Ok(Self { id, version })
    }

    pub fn text(self) -> String {
        match self.version {
            Some(version) => format!("{}.{version}", self.id),
            None => self.id.to_string(),
        }
    }
}

/// What this request already did, if it did. The same one asked for at the same time waits
/// for the end of the transaction. Refuses one that asked for something else.
pub async fn already_done(
    tx: &mut TenantTx,
    ctx: &Context,
    id: Uuid,
    asked: &Value,
) -> Result<Option<Done>> {
    sqlx::query("DELETE FROM views.requests WHERE at < now() - interval '30 days'")
        .execute(tx.conn())
        .await?;
    // The database always writes a value the same way, whatever the order it came in.
    let asked: String =
        sqlx::query_scalar("SELECT encode(sha256(convert_to($1::jsonb::text, 'UTF8')), 'hex')")
            .bind(asked)
            .fetch_one(tx.conn())
            .await?;
    let added = sqlx::query(
        "INSERT INTO views.requests (id, user_id, asked) VALUES ($1, $2, $3)
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(id)
    .bind(ctx.user_id())
    .bind(&asked)
    .execute(tx.conn())
    .await?;
    if added.rows_affected() == 1 {
        return Ok(None);
    }
    let same: Option<(String, Uuid)> = sqlx::query_as(
        "SELECT object, object_id FROM views.requests
         WHERE id = $1 AND user_id IS NOT DISTINCT FROM $2 AND asked = $3 AND object IS NOT NULL",
    )
    .bind(id)
    .bind(ctx.user_id())
    .bind(&asked)
    .fetch_optional(tx.conn())
    .await?;
    let (object, id) = same.ok_or_else(reason::request_used)?;
    Ok(Some(Done { object, id }))
}

pub async fn note(tx: &mut TenantTx, id: Uuid, done: &Done) -> Result<()> {
    sqlx::query("UPDATE views.requests SET object = $2, object_id = $3 WHERE id = $1")
        .bind(id)
        .bind(&done.object)
        .bind(done.id)
        .execute(tx.conn())
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_is_read_as_it_was_told() {
        for version in [None, Some(7)] {
            let request = Request::new(version);
            assert_eq!(Request::read(&request.text()).unwrap(), request);
        }
        for text in ["", "7", "x.7", &format!("{}.x", Uuid::nil())] {
            assert!(Request::read(text).is_err(), "{text}");
        }
    }
}
