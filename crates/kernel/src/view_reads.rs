//! The views that programs read, and that a change of the settings takes something from.
//! Whoever makes it is told before it is saved, and goes on if they want to: it never
//! prevents anything.

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use ts_rs::TS;
use uuid::Uuid;

use crate::auth::{MANAGE_CONNECTIONS, Reading, note_reading, readings};
use crate::culture::Labels;
use crate::environments::Settings;
use crate::{Context, Db, Error, Permission, Reason, Result, SettingsState, TenantTx};

/// A reading is only written again after this long: the day is enough.
const AGAIN: Duration = Duration::from_secs(3600);
/// Above this, those that are to be written again are forgotten.
const MANY: usize = 1_000;
/// To compare the settings, for someone who waits.
const LONGEST: Duration = Duration::from_secs(10);

/// What programs no longer find in a view.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, rename = "ViewLoss")]
pub enum Loss {
    /// It is still there without this one.
    Column {
        labels: Labels,
    },
    /// Its page is no longer in the menu.
    Menu,
    /// The list is no longer on its page.
    List,
    Page,
    /// Archived or deleted, as the next one.
    Object {
        labels: Labels,
    },
    Module {
        labels: Labels,
    },
}

/// A view that changes for those who read it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct BrokenView {
    /// For the programs.
    pub name: String,
    /// For the people, before the change.
    pub labels: Labels,
    pub losses: Vec<Loss>,
}

/// The same, with those who read it lately.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export)]
pub struct ReadView {
    #[serde(flatten)]
    #[ts(flatten)]
    view: BrokenView,
    /// How many connections.
    count: usize,
    /// Only for whoever manages those of everyone.
    connections: Option<Vec<Reading>>,
}

/// What was noted lately, so that most calls have nothing to write nor to wait for.
#[derive(Default)]
pub(crate) struct Noted(Mutex<HashMap<(Uuid, String), Instant>>);

impl Noted {
    /// Whether this one is to be written.
    fn take(&self, connection: Uuid, view: &str, now: Instant) -> bool {
        let is_recent = |at: &Instant| now.saturating_duration_since(*at) < AGAIN;
        let mut noted = self.0.lock().expect("never poisoned");
        if noted.len() > MANY {
            noted.retain(|_, at| is_recent(at));
        }
        let one = (connection, view.to_owned());
        if noted.get(&one).is_some_and(is_recent) {
            return false;
        }
        noted.insert(one, now);
        true
    }

    fn forget(&self, connection: Uuid, view: String) {
        let mut noted = self.0.lock().expect("never poisoned");
        noted.remove(&(connection, view));
    }
}

/// Notes that whoever asks read a view, if it is a program. It does not wait for it.
pub fn note(db: &Db, ctx: &Context, view: &str) {
    let Some(connection) = ctx.connection else {
        return;
    };
    if !db.noted().take(connection, view, Instant::now()) {
        return;
    }
    let (db, tenant_id, view) = (db.clone(), ctx.tenant_id, view.to_owned());
    tokio::spawn(async move {
        if let Err(error) = note_reading(&db, tenant_id, connection, &view).await {
            tracing::warn!(%error, %tenant_id, "the reading of a view was not noted");
            db.noted().forget(connection, view);
        }
    });
}

/// The views that such a change takes something from, among those that programs of this
/// tenant read lately. It has the settings `before`.
pub(crate) async fn broken(
    tx: &mut TenantTx,
    settings: &Settings,
    before: &SettingsState,
    after: &SettingsState,
) -> Result<Vec<ReadView>> {
    let views = changed(tx, settings, before, after).await?;
    with_readers(tx, views).await
}

async fn changed(
    tx: &mut TenantTx,
    settings: &Settings,
    before: &SettingsState,
    after: &SettingsState,
) -> Result<Vec<BrokenView>> {
    let mut views = Vec::new();
    for module in settings.modules() {
        views.extend(module.broken_views(tx, before, after).await?);
    }
    Ok(views)
}

async fn with_readers(tx: &mut TenantTx, views: Vec<BrokenView>) -> Result<Vec<ReadView>> {
    if views.is_empty() {
        return Ok(Vec::new());
    }
    let names: Vec<&str> = views.iter().map(|view| view.name.as_str()).collect();
    let mut readers: BTreeMap<String, Vec<Reading>> = BTreeMap::new();
    for (view, reading) in readings(tx, &names).await? {
        readers.entry(view).or_default().push(reading);
    }
    let named = tx.allows(MANAGE_CONNECTIONS);
    let read = views.into_iter().filter_map(|view| {
        let connections = readers.remove(&view.name)?;
        Some(ReadView {
            view,
            count: connections.len(),
            connections: named.then_some(connections),
        })
    });
    Ok(read.collect())
}

/// Refuses what this transaction did to the settings, if it takes something from a view
/// that programs read lately: whoever asks is to be told first. The settings as they still
/// are for the others are read apart.
pub(crate) async fn check(tx: &mut TenantTx) -> Result<()> {
    let settings = tx.settings();
    let tables: Vec<&str> = settings.tables().map(|table| table.name()).collect();
    // A version that is put in place was accepted as a whole.
    let concerned: bool = sqlx::query_scalar(
        "SELECT COALESCE(current_setting('app.settings_version', true), '') = ''
                AND EXISTS (SELECT FROM kernel.connection_views)
                AND EXISTS (SELECT FROM kernel.tracking
                            WHERE operation_id = kernel.current_operation()
                              AND table_name = ANY ($1))",
    )
    .bind(tables)
    .fetch_one(tx.conn())
    .await?;
    if !concerned {
        return Ok(());
    }
    let after = settings.read(tx).await?;
    let ctx = Context::unrestricted(tx.tenant_id(), "views");
    let mut former = tx.db().begin(&ctx, Permission::Member).await?;
    former.limit_time(LONGEST).await?;
    let before = settings.read(&mut former).await?;
    let views = changed(&mut former, &settings, &before, &after).await?;
    drop(former);
    let views = with_readers(tx, views).await?;
    if views.is_empty() {
        return Ok(());
    }
    Err(Error::conflict(Reason::ViewsRead { views }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reading_is_not_written_at_each_call() {
        let (noted, one, now) = (Noted::default(), Uuid::from_u128(1), Instant::now());
        assert!(noted.take(one, "accounts", now));
        assert!(!noted.take(one, "accounts", now + AGAIN / 2));
        assert!(noted.take(one, "contacts", now));
        assert!(noted.take(Uuid::from_u128(2), "accounts", now));
        assert!(noted.take(one, "accounts", now + AGAIN));
        // It could not be written.
        noted.forget(one, "contacts".to_owned());
        assert!(noted.take(one, "contacts", now));
    }
}
