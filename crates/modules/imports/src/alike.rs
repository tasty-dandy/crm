//! Rows that look like records, or like a row before them, for a duplicate rule that is not
//! sure. Nothing is refused for that: someone says of each one whether it is another record, or
//! which one it is, or not to import it. Until they do, it is set aside, before its file is
//! imported as well as after.
//!
//! Only ids are kept. Names and values are those that the records have when someone reads
//! them, and only for whoever sees these records.

use std::collections::{HashMap, HashSet};

use crm_kernel::actions::Action;
use crm_kernel::culture::{Language, Names};
use crm_kernel::{Context, Error, Result, TenantTx};
use crm_schemas::{AskedRecords, Likeness, LinkedRecord, Look, Similar};
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::cell::Cell;
use crate::file::same;
use crate::model::Object;
use crate::plan::{Plan, Values};
use crate::problem::{Problem, Wrong};
use crate::reason::Reason;
use crate::refusals::{CELLS, Sight};
use crate::runs::{Named, Run, State as RunState};
use crate::settling::{OpenedColumn, Settled, Settling};
use crate::work::{self, Again, Outcome, Pass};

/// Records told for a row, the nearest first.
pub const MOST: usize = 5;

const CREATE: Names = Names::new(
    "Créer quand même",
    "Create anyway",
    "Crear de todos modos",
    "Trotzdem anlegen",
    "Crea comunque",
);
const UPDATE: Names = Names::new(
    "Mettre à jour cette fiche",
    "Update this record",
    "Actualizar esta ficha",
    "Diesen Datensatz aktualisieren",
    "Aggiorna questa scheda",
);
const SKIP: Names = Names::new(
    "Ne pas importer",
    "Do not import",
    "No importar",
    "Nicht importieren",
    "Non importare",
);
const CREATE_ALL: Names = Names::new(
    "Toutes les créer quand même",
    "Create all of them anyway",
    "Crearlas todas de todos modos",
    "Alle trotzdem anlegen",
    "Creale tutte comunque",
);
const UPDATE_ALL: Names = Names::new(
    "Mettre à jour la fiche, quand il n'y en a qu'une",
    "Update the record, when there is only one",
    "Actualizar la ficha, cuando solo hay una",
    "Den Datensatz aktualisieren, wenn es nur einen gibt",
    "Aggiorna la scheda, quando ce n'è una sola",
);
const SKIP_ALL: Names = Names::new(
    "N'en importer aucune",
    "Import none of them",
    "No importar ninguna",
    "Keine davon importieren",
    "Non importarne nessuna",
);

/// What a row looks like, as it is kept.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Found {
    /// The nearest first.
    pub near: Vec<Likeness>,
    /// The first row of the file that it looks like.
    pub row: Option<i32>,
}

impl Found {
    pub fn is_empty(&self) -> bool {
        self.near.is_empty() && self.row.is_none()
    }

    /// The records, once each.
    pub fn owners(&self) -> Vec<Uuid> {
        let mut known = HashSet::new();
        let owners = self.near.iter().map(|one| one.owner);
        owners.filter(|id| known.insert(*id)).collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[ts(export, rename = "ImportAlikeChoice")]
pub enum Choice {
    /// It is another record.
    Create,
    /// It is this one.
    Update,
    Skip,
}

/// What someone said of a row, when it is written.
pub enum Decided {
    /// With what they were told.
    Create(Found),
    /// With the last event of the record then.
    Update { record: Uuid, event: Option<i64> },
}

/// A row to write, or to try.
#[derive(sqlx::FromRow)]
pub struct ToDo {
    pub number: i32,
    pub cells: Json<Vec<Cell>>,
    alike: Option<Json<Found>>,
    choice: Option<Choice>,
    chosen: Option<Uuid>,
    chosen_event: Option<i64>,
}

impl ToDo {
    /// A row that nobody said anything of.
    pub fn new(number: i32, cells: Vec<Cell>) -> Self {
        Self {
            number,
            cells: Json(cells),
            alike: None,
            choice: None,
            chosen: None,
            chosen_event: None,
        }
    }

    /// The row that it looks like, as whoever said what it is was told.
    pub fn told_row(&self) -> Option<i32> {
        let told = self.alike.as_ref().filter(|_| self.choice.is_some());
        told.and_then(|Json(found)| found.row)
    }

    pub fn decided(&self) -> Option<Decided> {
        match (self.choice?, self.chosen) {
            (Choice::Create, _) => {
                let told = self.alike.as_ref().map(|Json(found)| found.clone());
                Some(Decided::Create(told.unwrap_or_default()))
            }
            (Choice::Update, Some(record)) => Some(Decided::Update {
                record,
                event: self.chosen_event,
            }),
            _ => None,
        }
    }
}

/// Keeps what the rules compare in a row, for the next ones of its file.
pub async fn note(tx: &mut TenantTx, run: Uuid, number: i32, looks: &[Look]) -> sqlx::Result<()> {
    for look in looks {
        sqlx::query(
            "INSERT INTO imports.looks
                 (run_id, number, rule, record, rank, same, wholes, cut, keys)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) ON CONFLICT DO NOTHING",
        )
        .bind(run)
        .bind(number)
        .bind(look.rule)
        .bind(look.record)
        .bind(look.rank)
        .bind(&look.same)
        .bind(&look.wholes)
        .bind(&look.cut)
        .bind(&look.keys)
        .execute(tx.conn())
        .await?;
    }
    Ok(())
}

/// The first row of the file that this one looks like.
pub async fn first(tx: &mut TenantTx, run: Uuid, number: i32) -> sqlx::Result<Option<i32>> {
    sqlx::query_scalar("SELECT imports.first_alike($1, $2)")
        .bind(run)
        .bind(number)
        .fetch_one(tx.conn())
        .await
}

/// Those that wait for someone. `$2`: whether it is a trial, whose rows can be chosen again.
const WAITS: &str = "(CASE WHEN $2 THEN r.choice IS NULL AND r.state <> 'refused'
    ELSE r.state IN ('alike', 'retrying') END)";
/// Those that whoever asks knows about. `$3`: the records that they see, or nothing for all.
const SEEN: &str = "($3::uuid[] IS NULL OR r.alike ->> 'row' IS NOT NULL OR EXISTS (
    SELECT FROM jsonb_array_elements(r.alike -> 'near') n
    WHERE (n ->> 'owner')::uuid = ANY ($3)))";

/// Which of them are asked for.
#[derive(Debug, Default, Deserialize)]
pub struct Asked {
    /// Those that wait for someone, or the others. All of them without it.
    pub waiting: Option<bool>,
    /// A text that one of their cells has, or their number.
    search: Option<String>,
}

/// How many rows look like records, as whoever asks sees them.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ImportAlikeCounts")]
pub struct Counts {
    /// For someone.
    pub waiting: i32,
    /// Someone said what they are, or they were written and only told.
    pub others: i32,
    /// What can be said of all those that wait, in the order shown.
    pub actions: Vec<Action<Choice>>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ImportAlikeRows")]
pub struct Page {
    pub total: i32,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, rename = "ImportAlikeRow")]
pub struct Row {
    /// As the spreadsheet counts them: the titles are in the row 1.
    pub number: i32,
    /// That of the record that it gives.
    pub name: Option<String>,
    pub waiting: bool,
    /// Nothing of it is written, nor would be.
    #[serde(skip)]
    pub aside: bool,
    /// The records that it looks like, the nearest first.
    pub records: Vec<Near>,
    /// The first row of the file that it looks like.
    pub row: Option<i32>,
    pub choice: Option<Choice>,
    /// The record that was chosen, or the one that it made.
    pub record: Option<Named>,
    /// The chosen record changed since: the row will be refused, unless someone chooses again.
    pub changed_since: bool,
    /// What it held is no longer kept.
    pub emptied: bool,
}

#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, rename = "ImportAlikeRecord")]
pub struct Near {
    pub id: Uuid,
    pub name: String,
    pub archived: bool,
}

/// One of them, with all that its file had, beside the records that it looks like.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ImportAlikePage")]
pub struct Opened {
    #[serde(flatten)]
    pub row: Row,
    /// These records as they are now.
    pub similar: Option<Similar>,
    /// In the order of the file.
    pub columns: Vec<OpenedColumn>,
    /// In the order shown. None once it is imported.
    pub actions: Vec<Action<Choice>>,
}

/// What someone says of a row.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ImportAlikeChosen")]
pub struct Choosing {
    choice: Choice,
    /// The one to update.
    #[serde(default)]
    record: Option<Uuid>,
}

/// What someone says of all those that wait.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ImportAlikeChosenForAll")]
pub struct ChoosingAll {
    choice: Choice,
}

#[derive(sqlx::FromRow)]
struct Kept {
    number: i32,
    state: String,
    cells: Option<Json<Vec<Cell>>>,
    alike: Json<Found>,
    choice: Option<Choice>,
    chosen: Option<Uuid>,
    record_id: Option<Uuid>,
    waiting: bool,
    changed_since: bool,
    /// The record that the other row of the file made, or changed.
    other: Option<Uuid>,
}

const KEPT: &str = "r.number, r.state, r.cells, r.alike, r.choice, r.chosen, r.record_id,
    {WAITS} AS waiting,
    COALESCE($2 AND r.chosen IS NOT NULL AND EXISTS (SELECT FROM kernel.events e
        WHERE e.entity_id = r.chosen AND e.id > COALESCE(r.chosen_event, 0)), false)
        AS changed_since,
    (SELECT o.record_id FROM imports.rows o
     WHERE o.run_id = r.run_id AND o.number = (r.alike ->> 'row')::int) AS other";

impl Kept {
    /// The records to tell, with the one that the other row of the file made meanwhile.
    fn owners(&self) -> Vec<Uuid> {
        let mut all = self.alike.owners();
        all.extend(self.other.filter(|other| !all.contains(other)));
        all
    }
}

impl Settling<'_> {
    /// The records that whoever asks sees among those that the rows look like, or nothing when
    /// they see all of them.
    async fn seen(&self, tx: &mut TenantTx) -> Result<Option<Vec<Uuid>>> {
        let sees_all = self.object.and_then(Object::record).is_some_and(|record| {
            let mut in_charge = record.in_charge.iter();
            tx.allows(record.table.read) && in_charge.all(|one| tx.owners_seen(one.read).is_none())
        });
        if sees_all {
            return Ok(None);
        }
        let ids: Vec<Uuid> = sqlx::query_scalar(
            "SELECT DISTINCT (n ->> 'owner')::uuid
             FROM imports.rows r, jsonb_array_elements(r.alike -> 'near') n
             WHERE r.run_id = $1 AND r.alike IS NOT NULL",
        )
        .bind(self.run.id)
        .fetch_all(tx.conn())
        .await?;
        Ok(Some(self.records(tx, &ids).await?.into_keys().collect()))
    }

    async fn records(
        &self,
        tx: &mut TenantTx,
        ids: &[Uuid],
    ) -> Result<HashMap<Uuid, LinkedRecord>> {
        let record = self.object.and_then(Object::record);
        let Some(record) = record.filter(|_| !ids.is_empty()) else {
            return Ok(HashMap::new());
        };
        let seen = crm_schemas::records_seen(tx, record, AskedRecords::Ids(ids)).await?;
        Ok(seen.into_iter().map(|one| (one.id, one)).collect())
    }

    /// Those that wait, the others, then all those that are written, or would be.
    pub async fn count_alike(&self, tx: &mut TenantTx) -> Result<(i32, i32, i32)> {
        let any: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM imports.rows WHERE run_id = $1 AND alike IS NOT NULL)",
        )
        .bind(self.run.id)
        .fetch_one(tx.conn())
        .await?;
        if !any {
            return Ok((0, 0, 0));
        }
        let seen = self.seen(tx).await?;
        let query = format!(
            "SELECT count(*) FILTER (WHERE {WAITS})::int,
                 count(*) FILTER (WHERE NOT {WAITS})::int,
                 count(*) FILTER (WHERE r.state IN ('created', 'updated', 'unchanged'))::int
             FROM imports.rows r WHERE r.run_id = $1 AND r.alike IS NOT NULL AND {SEEN}"
        );
        Ok(sqlx::query_as(sqlx::AssertSqlSafe(query))
            .bind(self.run.id)
            .bind(self.run.trial)
            .bind(seen)
            .fetch_one(tx.conn())
            .await?)
    }

    /// With what can be said of all of them.
    pub async fn alike_counts(&self, tx: &mut TenantTx, busy: bool) -> Result<Counts> {
        let (waiting, others, _) = self.count_alike(tx).await?;
        let mut actions = Vec::new();
        if waiting > 0 {
            let off = self.off_choosing(tx, busy).await?;
            for (choice, names) in [
                (Choice::Create, CREATE_ALL),
                (Choice::Update, UPDATE_ALL),
                (Choice::Skip, SKIP_ALL),
            ] {
                actions.push(Action::new(choice, names, off.as_ref()));
            }
        }
        Ok(Counts {
            waiting,
            others,
            actions,
        })
    }

    pub async fn alike_page(
        &self,
        tx: &mut TenantTx,
        asked: &Asked,
        (limit, offset): (i64, i64),
    ) -> Result<Page> {
        let sight = self.sight(tx).await?;
        let seen = self.seen(tx).await?;
        let cells = CELLS.replace("{HIDDEN}", "$6");
        let from = format!(
            "FROM imports.rows r WHERE r.run_id = $1 AND r.alike IS NOT NULL AND {SEEN}
                 AND ($4::bool IS NULL OR {WAITS} = $4)
                 AND ($5::text IS NULL OR r.number::text = btrim($5)
                     OR strpos(schemas.plain_label({cells}), schemas.plain_label($5)) > 0)"
        );
        let search = asked.search.as_deref();
        let search = search.filter(|text| !text.trim().is_empty());
        let total: i32 =
            sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*)::int {from}")))
                .bind(self.run.id)
                .bind(self.run.trial)
                .bind(&seen)
                .bind(asked.waiting)
                .bind(search)
                .bind(sight.ranks())
                .fetch_one(tx.conn())
                .await?;
        let query = format!(
            "SELECT {} {from} ORDER BY r.number LIMIT $7 OFFSET $8",
            KEPT.replace("{WAITS}", WAITS)
        );
        let rows: Vec<Kept> = sqlx::query_as(sqlx::AssertSqlSafe(query))
            .bind(self.run.id)
            .bind(self.run.trial)
            .bind(&seen)
            .bind(asked.waiting)
            .bind(search)
            .bind(sight.ranks())
            .bind(limit)
            .bind(offset)
            .fetch_all(tx.conn())
            .await?;
        Ok(Page {
            total,
            rows: self.told_alike(tx, &rows, &sight).await?,
        })
    }

    async fn told_alike(
        &self,
        tx: &mut TenantTx,
        rows: &[Kept],
        sight: &Sight,
    ) -> Result<Vec<Row>> {
        let own = rows.iter().flat_map(|row| [row.chosen, row.record_id]);
        let mut ids: Vec<Uuid> = rows.iter().flat_map(Kept::owners).collect();
        ids.extend(own.flatten());
        ids.sort_unstable();
        ids.dedup();
        let known = self.records(tx, &ids).await?;
        let rows = rows.iter().map(|row| {
            let near = row.owners().into_iter().filter_map(|id| {
                let one = known.get(&id)?;
                Some(Near {
                    id,
                    name: one.name.clone(),
                    archived: one.archived,
                })
            });
            let record = row.chosen.or(row.record_id);
            let record = record.and_then(|id| known.get(&id)).map(|one| Named {
                id: one.id,
                name: one.name.clone(),
            });
            let cells = row.cells.as_ref().map(|Json(cells)| cells.as_slice());
            let name = cells.and_then(|cells| self.name_in(cells, sight));
            Row {
                number: row.number,
                name: name.or_else(|| record.as_ref().map(|one| one.name.clone())),
                waiting: row.waiting,
                aside: ["alike", "retrying", "abandoned"].contains(&row.state.as_str()),
                records: near.take(MOST).collect(),
                row: row.alike.row,
                choice: row.choice,
                record,
                changed_since: row.changed_since,
                emptied: row.cells.is_none(),
            }
        });
        Ok(rows.collect())
    }

    /// What people would call the record that these cells give.
    fn name_in(&self, cells: &[Cell], sight: &Sight) -> Option<String> {
        let object = self.object?;
        let mut values = Values::new();
        for column in &self.run.settings.columns {
            let mut headers = self.run.headers.iter();
            let at = headers.position(|name| same(name) == same(&column.name));
            let (Some(at), Some(field)) = (at, &column.field) else {
                continue;
            };
            let cell = sight.told(at, cells.get(at)?.clone());
            if !cell.is_empty() {
                values.insert(field.clone(), cell.told().into());
            }
        }
        object.title(&values)
    }

    async fn kept(&self, tx: &mut TenantTx, number: i32) -> Result<Kept> {
        let seen = self.seen(tx).await?;
        let query = format!(
            "SELECT {} FROM imports.rows r
             WHERE r.run_id = $1 AND r.number = $4 AND r.alike IS NOT NULL AND {SEEN}",
            KEPT.replace("{WAITS}", WAITS)
        );
        let found: Option<Kept> = sqlx::query_as(sqlx::AssertSqlSafe(query))
            .bind(self.run.id)
            .bind(self.run.trial)
            .bind(seen)
            .bind(number)
            .fetch_optional(tx.conn())
            .await?;
        found.ok_or(Error::NotFound)
    }

    /// What a row has beside the records that it looks like, and what can be said of it.
    pub async fn open_alike(
        &self,
        tx: &mut TenantTx,
        number: i32,
        language: Language,
    ) -> Result<Opened> {
        let found = self.kept(tx, number).await?;
        let sight = self.sight(tx).await?;
        let told = self.told_alike(tx, std::slice::from_ref(&found), &sight);
        let row = told.await?.pop().ok_or(Error::NotFound)?;
        let mut near = found.alike.near.clone();
        // No rule found it: it was not there yet.
        let of_row = found
            .other
            .filter(|id| !found.alike.owners().contains(id))
            .map(|id| Likeness {
                rule: Uuid::nil(),
                record: id,
                owner: id,
            });
        near.extend(of_row);
        let similar = match self.object.and_then(Object::record) {
            Some(record) => crm_schemas::likenesses(tx, self.tables, record, &near).await?,
            None => None,
        };
        let mut actions = Vec::new();
        if self.run.trial || found.state == "alike" {
            let busy = crate::receive::check_free(tx, self.import, None).await;
            let off = self.off_choosing(tx, busy.is_err()).await?;
            let emptied = Error::conflict(Reason::RowEmptied);
            let written = off.as_ref().or(row.emptied.then_some(&emptied));
            actions.push(Action::new(Choice::Create, CREATE, written));
            if row.records.iter().any(|one| !one.archived) {
                actions.push(Action::new(Choice::Update, UPDATE, written));
            }
            actions.push(Action::new(Choice::Skip, SKIP, off.as_ref()));
        }
        let mut cells = found.cells.map(|Json(cells)| cells).unwrap_or_default();
        for (at, cell) in cells.iter_mut().enumerate() {
            *cell = sight.told(at, std::mem::replace(cell, Cell::Empty));
        }
        Ok(Opened {
            similar,
            columns: match row.emptied {
                true => Vec::new(),
                false => self.columns_told(&sight, &cells, language),
            },
            actions,
            row,
        })
    }

    /// Why nothing can be said of them now.
    async fn off_choosing(&self, tx: &mut TenantTx, busy: bool) -> Result<Option<Error>> {
        if !self.run.trial {
            let off = self.run.off_settling(self.import, busy);
            return match off {
                Some(off) => Ok(Some(off)),
                None => self.trouble(tx).await,
            };
        }
        let reason = match self.run.state {
            _ if self.import.archived => Reason::ImportArchived,
            RunState::Running => Reason::TrialRunning,
            _ if !self.run.is_as(self.import) => Reason::ImportChanged,
            RunState::Done => return Ok(None),
            _ => Reason::NothingToImport,
        };
        Ok(Some(Error::conflict(reason)))
    }

    async fn check_choosing(&self, tx: &mut TenantTx) -> Result<()> {
        if !self.run.trial {
            crate::receive::check_free(tx, self.import, None).await?;
        }
        self.off_choosing(tx, false).await?.map_or(Ok(()), Err)
    }

    /// Says what a row is. It is tried again at once, or imported when its file is.
    pub async fn choose(
        &self,
        tx: &mut TenantTx,
        ctx: &Context,
        number: i32,
        Choosing { choice, record }: Choosing,
        language: Language,
    ) -> Result<Settled> {
        self.check_choosing(tx).await?;
        let found = self.kept(tx, number).await?;
        if !self.run.trial && found.state != "alike" {
            return Err(Error::conflict(Reason::RowSettled));
        }
        if choice == Choice::Skip {
            self.skip(tx, ctx, &[number]).await?;
            return Ok(Settled::default());
        }
        if found.cells.is_none() {
            return Err(Error::conflict(Reason::RowEmptied));
        }
        let record = record.filter(|_| choice == Choice::Update);
        // Only one of those that they were told about.
        let known = record.is_some_and(|id| found.owners().contains(&id));
        if choice == Choice::Update && !known {
            return Err(Error::NotFound);
        }
        self.note_choices(tx, ctx, choice, &[(number, record)])
            .await?;
        let todo: ToDo = sqlx::query_as(
            "SELECT number, cells, alike, choice, chosen, chosen_event FROM imports.rows
             WHERE run_id = $1 AND number = $2",
        )
        .bind(self.run.id)
        .bind(number)
        .fetch_one(tx.conn())
        .await?;
        let mut plan = match self.run.trial {
            true => {
                let (run, object) = (self.run, &self.import.object);
                Plan::of(tx, self.tables, object, &run.settings, &run.headers).await?
            }
            false => self.plan(tx).await?,
        };
        let pass = Pass {
            run: self.run.id,
            trial: self.run.trial,
            asks: true,
            again: (!self.run.trial).then(|| Again {
                cause: self.run.cause.unwrap_or_default(),
                anyway: false,
            }),
        };
        let outcome = work::settle(tx, &mut plan, &pass, &todo, &found.state).await?;
        if let Outcome::Refused(problems) = &outcome {
            // Nothing is saved: they can say something else of it.
            let why = problems.iter().map(|problem| problem.text(language));
            let why = why.collect::<Vec<_>>().join("\n");
            return Err(Error::conflict(Reason::ChoiceRefused { why }));
        }
        self.settled(tx, &plan, &outcome).await
    }

    async fn note_choices(
        &self,
        tx: &mut TenantTx,
        ctx: &Context,
        choice: Choice,
        rows: &[(i32, Option<Uuid>)],
    ) -> Result<()> {
        let (numbers, records): (Vec<i32>, Vec<Option<Uuid>>) = rows.iter().copied().unzip();
        sqlx::query(
            "UPDATE imports.rows r SET choice = $4, chosen = c.record, chosen_by = $5,
                 chosen_event = (SELECT max(id) FROM kernel.events WHERE entity_id = c.record)
             FROM unnest($2::int[], $3::uuid[]) c (number, record)
             WHERE r.run_id = $1 AND r.number = c.number",
        )
        .bind(self.run.id)
        .bind(numbers)
        .bind(records)
        .bind(choice)
        .bind(ctx.actor())
        .execute(tx.conn())
        .await?;
        Ok(())
    }

    /// These rows are not imported. They stay in the list of those that were given up.
    async fn skip(&self, tx: &mut TenantTx, ctx: &Context, numbers: &[i32]) -> Result<()> {
        let rows: Vec<_> = numbers.iter().map(|number| (*number, None)).collect();
        self.note_choices(tx, ctx, Choice::Skip, &rows).await?;
        self.leave_states(tx, numbers, "abandoned").await?;
        sqlx::query(
            "UPDATE imports.rows SET state = 'abandoned', abandoned_by = $3, settled_at = now(),
                 problems = $4, record_id = NULL
             WHERE run_id = $1 AND number = ANY ($2)",
        )
        .bind(self.run.id)
        .bind(numbers)
        .bind(ctx.actor())
        .bind(Json([Problem::new(None, Wrong::LeftOut)]))
        .execute(tx.conn())
        .await?;
        Ok(())
    }

    /// These rows leave the counts that they are in, for another one if there is one.
    async fn leave_states(&self, tx: &mut TenantTx, numbers: &[i32], to: &str) -> Result<()> {
        let states: Vec<(String, i32)> = sqlx::query_as(
            "SELECT state, count(*)::int FROM imports.rows
             WHERE run_id = $1 AND number = ANY ($2) GROUP BY state",
        )
        .bind(self.run.id)
        .bind(numbers)
        .fetch_all(tx.conn())
        .await?;
        for (state, count) in states {
            let change = match to {
                "waiting" => format!("{state} = {state} - $2"),
                to if to == state => continue,
                to => format!("{state} = {state} - $2, {to} = {to} + $2"),
            };
            let query = format!("UPDATE imports.runs SET {change} WHERE id = $1");
            sqlx::query(sqlx::AssertSqlSafe(query))
                .bind(self.run.id)
                .bind(count)
                .execute(tx.conn())
                .await?;
        }
        Ok(())
    }

    /// Says the same of all those that wait. Those that look like several records, or like none
    /// that can be updated, go on waiting when it is to update one.
    pub async fn choose_all(
        &self,
        tx: &mut TenantTx,
        ctx: &Context,
        ChoosingAll { choice }: ChoosingAll,
    ) -> Result<()> {
        self.check_choosing(tx).await?;
        let seen = self.seen(tx).await?;
        let query = format!(
            "SELECT r.number, r.alike, (SELECT o.record_id FROM imports.rows o
                 WHERE o.run_id = r.run_id AND o.number = (r.alike ->> 'row')::int) AS other
             FROM imports.rows r
             WHERE r.run_id = $1 AND r.alike IS NOT NULL AND {WAITS} AND {SEEN}
                 AND ($4 OR r.cells IS NOT NULL)
             ORDER BY r.number"
        );
        let rows: Vec<(i32, Json<Found>, Option<Uuid>)> =
            sqlx::query_as(sqlx::AssertSqlSafe(query))
                .bind(self.run.id)
                .bind(self.run.trial)
                .bind(seen)
                .bind(choice == Choice::Skip)
                .fetch_all(tx.conn())
                .await?;
        let chosen: Vec<(i32, Option<Uuid>)> = match choice {
            Choice::Update => self.only_ones(tx, &rows).await?,
            _ => rows.iter().map(|(number, ..)| (*number, None)).collect(),
        };
        if chosen.is_empty() {
            return Err(Error::conflict(match rows.is_empty() {
                true => Reason::NothingToChoose,
                false => Reason::NoneLooksLikeOnlyOne,
            }));
        }
        let numbers: Vec<i32> = chosen.iter().map(|(number, _)| *number).collect();
        if choice == Choice::Skip {
            return self.skip(tx, ctx, &numbers).await;
        }
        self.note_choices(tx, ctx, choice, &chosen).await?;
        if !self.run.trial {
            // As many refused rows, until they are done.
            self.leave_states(tx, &numbers, "refused").await?;
            self.mark(tx, &numbers, "retrying").await?;
            return self.launch(tx, ctx, numbers.len(), false).await;
        }
        self.leave_states(tx, &numbers, "waiting").await?;
        self.mark(tx, &numbers, "waiting").await?;
        sqlx::query(
            "UPDATE imports.runs SET state = 'running', ended_at = NULL, worked_at = now()
             WHERE id = $1",
        )
        .bind(self.run.id)
        .execute(tx.conn())
        .await?;
        Ok(())
    }

    async fn mark(&self, tx: &mut TenantTx, numbers: &[i32], state: &str) -> Result<()> {
        sqlx::query(
            "UPDATE imports.rows SET state = $3, problems = NULL, record_id = NULL
             WHERE run_id = $1 AND number = ANY ($2)",
        )
        .bind(self.run.id)
        .bind(numbers)
        .bind(state)
        .execute(tx.conn())
        .await?;
        Ok(())
    }

    /// The rows that look like a single record that can be updated. A record is updated by one
    /// row only: the others of the file go on waiting.
    async fn only_ones(
        &self,
        tx: &mut TenantTx,
        rows: &[(i32, Json<Found>, Option<Uuid>)],
    ) -> Result<Vec<(i32, Option<Uuid>)>> {
        let owners = |(_, found, other): &(i32, Json<Found>, Option<Uuid>)| {
            let mut all = found.owners();
            all.extend(other.filter(|other| !all.contains(other)));
            all
        };
        let mut ids: Vec<Uuid> = rows.iter().flat_map(owners).collect();
        ids.sort_unstable();
        ids.dedup();
        let known = self.records(tx, &ids).await?;
        let taken: Vec<Uuid> = sqlx::query_scalar(
            "SELECT record_id FROM imports.rows WHERE run_id = $1 AND record_id = ANY ($2)",
        )
        .bind(self.run.id)
        .bind(&ids)
        .fetch_all(tx.conn())
        .await?;
        let mut taken: HashSet<Uuid> = taken.into_iter().collect();
        let chosen = rows.iter().filter_map(|row| {
            // Another row of a trial is no record yet, but could be the same one.
            if row.1.row.is_some() && row.2.is_none() {
                return None;
            }
            let mut owners = owners(row).into_iter();
            let active = owners.by_ref().filter_map(|id| known.get(&id));
            let active: Vec<Uuid> = active
                .filter(|one| !one.archived)
                .map(|one| one.id)
                .collect();
            match active[..] {
                [one] if taken.insert(one) => Some((row.0, Some(one))),
                _ => None,
            }
        });
        Ok(chosen.collect())
    }
}

impl Run {
    /// Whether its import is still as it was for this run.
    fn is_as(&self, import: &crate::store::Import) -> bool {
        self.version == import.version
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(owner: u128) -> Likeness {
        Likeness {
            rule: Uuid::nil(),
            record: Uuid::from_u128(owner),
            owner: Uuid::from_u128(owner),
        }
    }

    #[test]
    fn a_record_is_told_once_however_many_rules_find_it() {
        let found = Found {
            near: vec![near(2), near(1), near(2)],
            row: None,
        };
        assert_eq!(found.owners(), [2, 1].map(Uuid::from_u128));
        assert!(!found.is_empty());
        assert!(Found::default().is_empty());
        let row = Found {
            near: Vec::new(),
            row: Some(3),
        };
        assert!(!row.is_empty());
    }

    #[test]
    fn what_someone_said_goes_with_what_they_were_told() {
        let mut todo = ToDo::new(4, Vec::new());
        assert!(todo.decided().is_none());
        todo.alike = Some(Json(Found {
            near: vec![near(1)],
            row: None,
        }));
        assert!(todo.decided().is_none());
        todo.choice = Some(Choice::Create);
        let Some(Decided::Create(told)) = todo.decided() else {
            panic!("another record");
        };
        assert_eq!(told.owners(), [Uuid::from_u128(1)]);
        (todo.choice, todo.chosen) = (Some(Choice::Update), Some(Uuid::from_u128(1)));
        todo.chosen_event = Some(7);
        let Some(Decided::Update { record, event }) = todo.decided() else {
            panic!("this record");
        };
        assert_eq!((record, event), (Uuid::from_u128(1), Some(7)));
    }
}
