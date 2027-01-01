//! Which messages wait for which. Those of the same sender, about the same identifier and
//! the same object, are done in the order that they came, whatever their methods: done
//! before the one of 10:00, the one of 11:00 would be undone by it. So one in error keeps
//! all those that came after it, until it is done or given up.
//!
//! The object is the one that the first step of their transaction writes, with the settings
//! of now: nothing of it is kept with a message, that would have to follow the settings.
//! Without an identifier, or without anything to do, a message keeps nobody.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::{Result, TenantTx};

/// A message that a module does something with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expected {
    pub service: Uuid,
    pub version: String,
    pub method: String,
    /// Name of the type of record that it is about.
    pub object: String,
}

/// All of them, as the database is given them: see `expected!`.
#[derive(Default)]
pub(super) struct AllExpected {
    pub services: Vec<Uuid>,
    pub versions: Vec<String>,
    pub methods: Vec<String>,
    pub objects: Vec<String>,
}

impl AllExpected {
    pub async fn read(tx: &mut TenantTx) -> Result<Self> {
        let settings = tx.settings();
        let mut all = Self::default();
        for module in settings.modules() {
            for one in module.all_expected(tx).await? {
                all.services.push(one.service);
                all.versions.push(one.version);
                all.methods.push(one.method);
                all.objects.push(one.object);
            }
        }
        Ok(all)
    }
}

/// `$1` to `$4`: the four lists of [`AllExpected`].
macro_rules! expected {
    () => {
        "expected AS (
             SELECT * FROM unnest($1::uuid[], $2::text[], $3::text[], $4::text[])
                 AS one (service_id, contract_version, method, object))"
    };
}

/// A message `$m` with what is expected of it, in `$o`.
macro_rules! with_expected {
    ($m:literal, $o:literal) => {
        concat!(
            "kernel.incoming ",
            $m,
            " LEFT JOIN expected ",
            $o,
            " ON (",
            $o,
            ".service_id, ",
            $o,
            ".contract_version, ",
            $o,
            ".method) = (",
            $m,
            ".service_id, ",
            $m,
            ".contract_version, ",
            $m,
            ".method)"
        )
    };
}

/// Whether the message `m` waits for another one: one before it that is not done yet, or
/// that may be about the same thing as long as nobody knows what it is about.
macro_rules! held {
    () => {
        concat!(
            "(EXISTS (
                 SELECT FROM ",
            with_expected!("e", "p"),
            "    WHERE p.object = o.object AND e.sender = m.sender
                     AND e.external_id = m.external_id
                     AND (e.process_at IS NOT NULL OR e.error IS NOT NULL)
                     AND e.abandoned_at IS NULL
                     AND (e.received_at, e.event_id) < (m.received_at, m.event_id))
              OR EXISTS (
                 SELECT FROM ",
            with_expected!("e", "p"),
            "    WHERE e.identify_at IS NOT NULL AND p.object = o.object
                     AND e.sender = m.sender AND e.abandoned_at IS NULL
                     AND (e.received_at, e.event_id) < (m.received_at, m.event_id)))"
        )
    };
}

pub(super) use {expected, held, with_expected};

/// The message in error that others wait for.
pub(super) type Blocking = (Uuid, DateTime<Utc>);

/// Which one each of these waits for, among those that wait for one in error.
pub(super) async fn blocking(
    tx: &mut TenantTx,
    events: Vec<Uuid>,
) -> Result<HashMap<Uuid, Blocking>> {
    if events.is_empty() {
        return Ok(HashMap::new());
    }
    let all = AllExpected::read(tx).await?;
    let found: Vec<(Uuid, Uuid, DateTime<Utc>)> = sqlx::query_as(concat!(
        "WITH ",
        expected!(),
        "SELECT m.event_id, first.event_id, first.received_at
         FROM ",
        with_expected!("m", "o"),
        " CROSS JOIN LATERAL (
             SELECT e.event_id, e.received_at FROM ",
        with_expected!("e", "p"),
        "    WHERE p.object = o.object AND e.sender = m.sender
                 AND e.external_id = m.external_id
                 AND (e.process_at IS NOT NULL OR e.error IS NOT NULL)
                 AND e.error IS NOT NULL AND e.abandoned_at IS NULL
                 AND (e.received_at, e.event_id) < (m.received_at, m.event_id)
             ORDER BY e.received_at, e.event_id LIMIT 1) first
         WHERE m.event_id = ANY ($5) AND m.process_at IS NOT NULL"
    ))
    .bind(&all.services)
    .bind(&all.versions)
    .bind(&all.methods)
    .bind(&all.objects)
    .bind(events)
    .fetch_all(tx.conn())
    .await?;
    let found = found.into_iter();
    Ok(found.map(|(one, first, at)| (one, (first, at))).collect())
}
