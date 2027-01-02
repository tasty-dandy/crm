//! What is known of a file that was sent: how far it is, what it did, and what can be done
//! with it.

use chrono::{DateTime, Utc};
use crm_kernel::actions::Action;
use crm_kernel::culture::{Labels, Names};
use crm_kernel::{Context, Error, Result, TenantTx, events};
use crm_schemas::{AskedRecords, Table};
use serde::Serialize;
use serde_json::{Map, Value};
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::model::{Object, Settings};
use crate::problem::Problem;
use crate::reason::Reason;
use crate::store::Import;

/// Names of the records that an undoing leaves, before the others are only counted.
const MOST_NAMED: usize = 100;

const TO_IMPORT: Names = Names::new("Importer", "Import", "Importar", "Importieren", "Importa");
const UNDO: Names = Names::new(
    "Annuler cet import",
    "Undo this import",
    "Anular esta importación",
    "Diesen Import rückgängig machen",
    "Annulla questa importazione",
);
const DOWNLOAD: Names = Names::new(
    "Télécharger les lignes refusées",
    "Download the refused rows",
    "Descargar las filas rechazadas",
    "Abgelehnte Zeilen herunterladen",
    "Scarica le righe rifiutate",
);

/// Of the rows that an import refused, that wait for someone.
const DOWNLOAD_LEFT: Names = Names::new(
    "Télécharger les refus",
    "Download the refusals",
    "Descargar los rechazos",
    "Ablehnungen herunterladen",
    "Scarica i rifiuti",
);
const RETRY: Names = Names::new(
    "Réessayer tous les refus",
    "Try all the refusals again",
    "Reintentar todos los rechazos",
    "Alle Ablehnungen erneut versuchen",
    "Riprova tutti i rifiuti",
);

const AGAIN: Names = Names::new(
    "Essayer de nouveau",
    "Try again",
    "Probar de nuevo",
    "Erneut testen",
    "Prova di nuovo",
);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ImportRunAction")]
pub enum RunAction {
    Import,
    Undo,
    Download,
    Retry,
    /// A trial, without sending its file again.
    Again,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, sqlx::Type, TS, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[ts(export, rename = "ImportRunState")]
#[schemars(rename = "ImportRunState")]
pub enum State {
    Running,
    Done,
    /// It did not go on to the end: what was written before stays.
    Stopped,
    Undoing,
    Undone,
}

/// A file that was sent.
#[derive(Clone, Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export, rename = "ImportRun")]
pub struct Run {
    pub id: Uuid,
    pub import_id: Uuid,
    /// Nothing is written.
    pub trial: bool,
    pub state: State,
    /// Why it stopped, as in a refusal.
    #[sqlx(json(nullable))]
    #[ts(type = "{ reason: string } | null")]
    pub stopped: Option<Map<String, Value>>,
    pub file: String,
    /// Columns that the import does not know.
    pub ignored: Vec<String>,
    /// Rows of the file.
    pub total: i32,
    pub created: i32,
    pub updated: i32,
    pub unchanged: i32,
    /// Those that wait for someone, or that are being tried again.
    pub refused: i32,
    /// They look like records: someone has to say whether they are the same ones.
    pub alike: i32,
    /// Refused, then given up, or left out on purpose.
    pub abandoned: i32,
    /// Refused rows are being tried again, all together. The counts say how many were asked for
    /// the last time, and what became of them.
    pub retrying: bool,
    pub retried: i32,
    pub retried_entered: i32,
    pub retried_refused: i32,
    pub retried_alike: i32,
    pub retried_by: Option<String>,
    pub retried_at: Option<DateTime<Utc>>,
    /// Why it stopped before the last one, as in a refusal.
    #[sqlx(json(nullable))]
    #[ts(type = "{ reason: string } | null")]
    pub retry_stopped: Option<Map<String, Value>>,
    /// Once it is undone.
    pub archived: i32,
    pub restored: i32,
    pub kept: i32,
    /// Name of who sent it, and of their connection if a program did.
    pub by: Option<String>,
    pub connection: Option<String>,
    pub at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
    pub undone_by: Option<String>,
    pub undone_at: Option<DateTime<Utc>>,
    #[serde(skip)]
    actor: String,
    #[serde(skip)]
    connection_id: Option<Uuid>,
    #[serde(skip)]
    pub version: i32,
    #[serde(skip)]
    pub headers: Vec<String>,
    #[serde(skip)]
    pub settings: Json<Settings>,
    #[serde(skip)]
    pub cause: Option<Uuid>,
    /// What its rows held is there until then.
    #[serde(skip)]
    pub keep_until: Option<DateTime<Utc>>,
}

/// With what can be done with it.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ImportRunDetail")]
pub struct Detail {
    #[serde(flatten)]
    pub run: Run,
    /// In the order shown.
    pub actions: Vec<Action<RunAction>>,
}

/// What is going to start, if the rows of a trial are imported.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ImportStart")]
pub struct Start {
    pub labels: Labels,
    /// Or a workflow.
    pub automation: bool,
    /// How many records it is about, or how many at most when it depends on each one.
    pub count: i32,
    pub at_most: bool,
}

/// What undoing a run would do.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ImportUndoing")]
pub struct Undoing {
    pub archived: i32,
    pub restored: i32,
    /// Changed since, or that the person does not see.
    pub kept: i32,
    /// Those of them that the person sees: the first ones only.
    pub names: Vec<Named>,
}

#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, rename = "ImportedRecord")]
pub struct Named {
    pub id: Uuid,
    pub name: String,
}

const COLUMNS: &str = "r.id, r.import_id, r.trial, r.state, r.stopped, r.file, r.ignored, r.total,
    r.created, r.updated, r.unchanged, r.refused, r.alike, r.abandoned, r.retrying, r.retried,
    r.retried_entered, r.retried_refused, r.retried_alike, t.name AS retried_by, r.retried_at, r.retry_stopped,
    r.archived, r.restored, r.kept,
    COALESCE(m.name, substring(r.actor FROM '^token:(.*)$')) AS by, c.name AS connection, r.at,
    r.ended_at, u.name AS undone_by, r.undone_at, r.actor,
    r.connection AS connection_id, r.version, r.headers, r.settings, r.cause,
    r.keep_until";
const FROM: &str = "FROM imports.runs r
    LEFT JOIN kernel.members m ON r.actor = 'user:' || m.user_id
    LEFT JOIN kernel.members u ON r.undone_by = 'user:' || u.user_id
    LEFT JOIN kernel.members t ON r.retried_by = 'user:' || t.user_id
    LEFT JOIN kernel.connections c ON c.id = r.connection";

pub async fn find(tx: &mut TenantTx, id: Uuid) -> Result<Run> {
    let query = format!("SELECT {COLUMNS} {FROM} WHERE r.id = $1");
    let found = sqlx::query_as(sqlx::AssertSqlSafe(query)).bind(id);
    found
        .fetch_optional(tx.conn())
        .await?
        .ok_or(Error::NotFound)
}

/// Those that wrote something, the last one first.
pub async fn of_import(tx: &mut TenantTx, import: Uuid, limit: i64) -> Result<Vec<Run>> {
    let query = format!(
        "SELECT {COLUMNS} {FROM} WHERE r.import_id = $1 AND NOT r.trial
         ORDER BY r.at DESC, r.id DESC LIMIT $2"
    );
    let found = sqlx::query_as(sqlx::AssertSqlSafe(query));
    Ok(found.bind(import).bind(limit).fetch_all(tx.conn()).await?)
}

/// The last one of each import.
pub async fn last(tx: &mut TenantTx, imports: &[Import]) -> Result<Vec<Run>> {
    let ids: Vec<Uuid> = imports
        .iter()
        .filter_map(|import| import.last_run)
        .collect();
    let query = format!("SELECT {COLUMNS} {FROM} WHERE r.id = ANY ($1)");
    let found = sqlx::query_as(sqlx::AssertSqlSafe(query)).bind(ids);
    Ok(found.fetch_all(tx.conn()).await?)
}

/// The imports that are not done with a file.
pub async fn busy(tx: &mut TenantTx) -> Result<Vec<Uuid>> {
    Ok(sqlx::query_scalar(
        "SELECT DISTINCT import_id FROM imports.runs
         WHERE NOT trial AND (state IN ('running', 'undoing') OR retrying)",
    )
    .fetch_all(tx.conn())
    .await?)
}

impl Run {
    pub fn is_underway(&self) -> bool {
        matches!(self.state, State::Running | State::Undoing) || self.retrying
    }

    /// Whoever asks sent its file, in the same way: they have all of it already.
    pub fn is_sent_by(&self, ctx: &Context) -> bool {
        self.actor == ctx.actor() && self.connection_id == ctx.connection()
    }

    /// Why its rows cannot be imported now.
    pub fn off_import(&self, import: &Import, running: bool) -> Option<Error> {
        let refused = |reason| Some(Error::conflict(reason));
        if !self.trial {
            return refused(Reason::AlreadyImported);
        }
        if import.archived {
            return refused(Reason::ImportArchived);
        }
        match self.state {
            State::Running => return refused(Reason::TrialRunning),
            // What kept it from going on keeps the import too.
            State::Stopped => return refused(Reason::NothingToImport),
            _ => {}
        }
        if self.version != import.version {
            return refused(Reason::ImportChanged);
        }
        if self.created + self.updated == 0 {
            return refused(match self.alike {
                0 => Reason::NothingToImport,
                _ => Reason::ChooseFirst,
            });
        }
        if running {
            return refused(Reason::ImportRunning);
        }
        None
    }

    /// Why its file cannot be tried again without being sent. Only whoever sent it is offered
    /// to: a column that goes elsewhere would show what was masked to the others.
    pub fn off_again(&self, import: &Import) -> Option<Error> {
        let refused = |reason| Some(Error::conflict(reason));
        if !self.trial {
            return refused(Reason::AlreadyImported);
        }
        import
            .archived
            .then(|| Error::conflict(Reason::ImportArchived))
    }

    /// Why it cannot be undone now.
    pub fn off_undo(
        &self,
        import: &Import,
        object: Option<&Object>,
        tx: &TenantTx,
    ) -> Option<Error> {
        let refused = |reason| Some(Error::conflict(reason));
        if self.state == State::Undone {
            return refused(Reason::AlreadyUndone);
        }
        if self.is_underway() {
            return refused(Reason::ImportRunning);
        }
        if import.last_run != Some(self.id) {
            return refused(Reason::NotLastRun);
        }
        if import.archived {
            return refused(Reason::ImportArchived);
        }
        if self.created + self.updated == 0 {
            return refused(Reason::NothingToUndo);
        }
        let Some(object) = object else {
            return refused(Reason::ObjectGone);
        };
        let archive = object.archive();
        match self.created {
            0 => None,
            _ => tx.context().require(archive).err(),
        }
    }

    pub fn off_download(&self, object: Option<&Object>) -> Option<Error> {
        let refused = |reason| Some(Error::conflict(reason));
        if self.refused == 0 {
            return refused(Reason::NothingRefused);
        }
        if self.keep_until.is_none() {
            return refused(Reason::RowsGone);
        }
        // Nobody can say any more who sees what they hold.
        object
            .is_none()
            .then(|| Error::conflict(Reason::ObjectGone))
    }

    /// Why its refused rows cannot be settled now, whatever they hold.
    pub fn off_settling(&self, import: &Import, running: bool) -> Option<Error> {
        let refused = |reason| Some(Error::conflict(reason));
        if self.trial {
            return refused(Reason::NotImportedYet);
        }
        if running || self.is_underway() {
            return refused(Reason::ImportRunning);
        }
        if self.state == State::Undone {
            return refused(Reason::AlreadyUndone);
        }
        import
            .archived
            .then(|| Error::conflict(Reason::ImportArchived))
    }

    /// Why none of them can be tried again. `plan`: what the import refuses as it is now.
    pub fn off_retry(&self, import: &Import, running: bool, plan: Option<Error>) -> Option<Error> {
        if let Some(refused) = self.off_settling(import, running) {
            return Some(refused);
        }
        if self.refused == 0 {
            return Some(Error::conflict(Reason::NothingRefused));
        }
        if self.keep_until.is_none() {
            return Some(Error::conflict(Reason::RowsGone));
        }
        plan
    }

    pub fn retry(&self, off: Option<&Error>) -> Action<RunAction> {
        Action::new(RunAction::Retry, RETRY, off)
    }

    pub fn detail(
        self,
        import: &Import,
        object: Option<&Object>,
        tx: &TenantTx,
        running: bool,
    ) -> Detail {
        let mut actions = Vec::new();
        if self.refused > 0 {
            let off = self.off_download(object);
            let names = if self.trial { DOWNLOAD } else { DOWNLOAD_LEFT };
            actions.push(Action::new(RunAction::Download, names, off.as_ref()));
        }
        if self.trial && self.is_sent_by(tx.context()) {
            let off = self.off_again(import);
            actions.push(Action::new(RunAction::Again, AGAIN, off.as_ref()));
        }
        // Each one only where it has a sense.
        actions.push(match self.trial {
            true => {
                let off = self.off_import(import, running);
                Action::new(RunAction::Import, TO_IMPORT, off.as_ref())
            }
            false => {
                let off = self.off_undo(import, object, tx);
                Action::new(RunAction::Undo, UNDO, off.as_ref())
            }
        });
        Detail { run: self, actions }
    }

    /// What its records would start, once it is known how many they are.
    pub async fn starts(&self, tx: &mut TenantTx, object: &Object) -> Result<Vec<Start>> {
        let [created, updated, ..] = object.written.object().events else {
            return Ok(Vec::new());
        };
        let columns = self.settings.columns.iter();
        let fields: Vec<&str> = columns.filter_map(|one| one.field.as_deref()).collect();
        // Only what goes with them may change: it is not a change of the record.
        let beside = object.slots.iter().any(|slot| {
            let filled = fields.contains(&slot.name.as_str());
            filled && slot.part.is_some()
        });
        let mut starts = Vec::new();
        for (event, count, changed) in [
            (created, self.created, None),
            (updated, self.updated, Some(&fields[..])),
        ] {
            if count == 0 {
                continue;
            }
            let all = crm_workflows::starting(tx, object.name(), event.name(), changed).await?;
            starts.extend(all.into_iter().map(|one| Start {
                labels: one.labels,
                automation: one.automation,
                count,
                at_most: one.sometimes || (beside && changed.is_some()),
            }));
        }
        Ok(starts)
    }

    /// What undoing it would do now.
    pub async fn undoing(
        &self,
        tx: &mut TenantTx,
        tables: &'static [Table],
        import: &Import,
    ) -> Result<Undoing> {
        let object = Object::of(tx, tables, &import.object).await?;
        let rows: Vec<(Uuid, bool)> = sqlx::query_as(
            "SELECT record_id, state = 'created' FROM imports.rows
             WHERE run_id = $1 AND state IN ('created', 'updated') AND undone IS NULL
                 AND record_id IS NOT NULL
             ORDER BY number",
        )
        .bind(self.id)
        .fetch_all(tx.conn())
        .await?;
        let ids: Vec<Uuid> = rows.iter().map(|(id, _)| *id).collect();
        let root = self.cause.unwrap_or_default();
        let apart = events::changed_apart(tx, &ids, root).await?;
        let mut undoing = Undoing {
            archived: 0,
            restored: 0,
            kept: 0,
            names: Vec::new(),
        };
        let seen: std::collections::HashSet<Uuid> = match object.record() {
            Some(record) => {
                let seen = crm_schemas::records_seen(tx, record, AskedRecords::Ids(&ids)).await?;
                let mut names = seen.iter().filter(|one| apart.contains(&one.id));
                let names = names.by_ref().take(MOST_NAMED).map(|one| Named {
                    id: one.id,
                    name: one.name.clone(),
                });
                undoing.names = names.collect();
                seen.iter().map(|one| one.id).collect()
            }
            None => Default::default(),
        };
        for (id, created) in rows {
            let count = match created {
                _ if apart.contains(&id) || !seen.contains(&id) => &mut undoing.kept,
                true => &mut undoing.archived,
                false => &mut undoing.restored,
            };
            *count += 1;
        }
        Ok(undoing)
    }
}

/// Names of the records that an undoing left, and why each one was.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ImportLeft")]
pub struct Left {
    /// `None` if the person does not see it.
    pub record: Option<Named>,
    pub why: String,
}

pub async fn left(
    tx: &mut TenantTx,
    run: Uuid,
    object: Option<&Object>,
    language: crm_kernel::culture::Language,
) -> Result<Vec<Left>> {
    let rows: Vec<(Uuid, Json<Problem>)> = sqlx::query_as(
        "SELECT record_id, left_as FROM imports.rows
         WHERE run_id = $1 AND undone = 'kept' ORDER BY number LIMIT $2",
    )
    .bind(run)
    .bind(MOST_NAMED as i64)
    .fetch_all(tx.conn())
    .await?;
    let ids: Vec<Uuid> = rows.iter().map(|(id, _)| *id).collect();
    let mut names = match object.and_then(Object::record) {
        Some(record) if !ids.is_empty() => {
            let seen = crm_schemas::records_seen(tx, record, AskedRecords::Ids(&ids)).await?;
            seen.into_iter().map(|one| (one.id, one.name)).collect()
        }
        _ => std::collections::HashMap::new(),
    };
    let left = rows.into_iter().map(|(id, Json(problem))| Left {
        record: names.remove(&id).map(|name| Named { id, name }),
        why: problem.text(language),
    });
    Ok(left.collect())
}
