//! What becomes of a refused row once its file is done: someone opens it, corrects it, says
//! once what a word means, tries all of them again, or gives one up.
//!
//! A row is read again with the import as it is now: a value added to a list, a word that was
//! explained or a date written in another way count for the rows that wait too. One row is
//! done while the person waits; several go on by themselves, as the files do ([`crate::work`]).

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Utc};
use crm_kernel::actions::Action;
use crm_kernel::culture::{Labels, Language, Names};
use crm_kernel::{Context, Error, Result, TenantTx};
use crm_schemas::{FieldType, Table};
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::alike::ToDo;
use crate::cell::Cell;
use crate::convert::{Form, Words, plain};
use crate::file::{MAX_CELL, same};
use crate::model::{Column, Object};
use crate::plan::Plan;
use crate::problem::{Problem, WORDS};
use crate::reading::Choice;
use crate::reason::Reason;
use crate::receive::check_free;
use crate::refusals::{Refused, Sight};
use crate::runs::{Named, Run};
use crate::slots;
use crate::store::{self, Import};
use crate::work::{self, Again, Outcome, Pass};

/// Rows that are named, before the others are only counted.
const MOST_NAMED: usize = 5;

const CORRECT: Names = Names::new(
    "Corriger et importer",
    "Correct and import",
    "Corregir e importar",
    "Korrigieren und importieren",
    "Correggi e importa",
);
const ABANDON: Names = Names::new(
    "Abandonner la ligne",
    "Give up the row",
    "Abandonar la fila",
    "Zeile aufgeben",
    "Abbandona la riga",
);
const LEARN: Names = Names::new(
    "Corriger toutes ces lignes",
    "Correct all these rows",
    "Corregir todas estas filas",
    "Alle diese Zeilen korrigieren",
    "Correggi tutte queste righe",
);

#[derive(Clone, Copy, Debug, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ImportRowAction")]
pub enum RowAction {
    Correct,
    Abandon,
    /// To say what a word means, for all the rows that have it.
    Learn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, sqlx::Type, TS)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[ts(export, rename = "ImportRowState")]
pub enum RowState {
    Refused,
    Retrying,
    Abandoned,
}

/// A refused row, with all that its file had.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ImportRowPage")]
pub struct Opened {
    pub number: i32,
    pub state: RowState,
    /// What it had is no longer kept: only its number and its reasons are.
    pub emptied: bool,
    pub abandoned_by: Option<String>,
    pub abandoned_at: Option<DateTime<Utc>>,
    /// In the order of the file.
    pub columns: Vec<OpenedColumn>,
    /// What is wrong besides its columns.
    pub problems: Vec<Explained>,
    /// In the order shown. None once it is given up, nor for a trial.
    pub actions: Vec<Action<RowAction>>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ImportRowColumn")]
pub struct OpenedColumn {
    /// Its title in the file.
    pub name: String,
    /// As the file writes it.
    pub text: String,
    /// It leads to records that the person does not see.
    pub hidden: bool,
    /// Only its end is told. Sent back as it was told, the row keeps what the file has.
    pub masked: bool,
    pub problems: Vec<Explained>,
    /// How to correct it. `None` when it is not imported.
    pub input: Option<Input>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ImportRowProblem")]
pub struct Explained {
    pub text: String,
    /// Those that it is about, that the person sees, with what has their properties.
    pub records: Vec<RecordTold>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ImportRowRecord")]
pub struct RecordTold {
    pub target: String,
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ImportRowInput")]
pub struct Input {
    #[serde(rename = "type")]
    pub field_type: FieldType,
    /// How a date or a number is written.
    pub form: Option<Form>,
    /// For a list: those that can be chosen.
    pub choices: Vec<Choice>,
    /// The one that the cell already means: its key, or `true` and `false`.
    pub chosen: Option<String>,
    pub word: Option<WordToLearn>,
}

/// A word that the import does not know.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ImportWordToLearn")]
pub struct WordToLearn {
    pub word: String,
    /// The list that does not have it.
    pub list: Option<String>,
    /// How many refused rows have it, this one too, and the first of the others.
    pub rows: i64,
    pub others: Vec<i32>,
}

/// What someone corrects in a row.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ImportCorrection")]
pub struct Correction {
    /// By title, written as in the file, or the key of what was chosen. The other columns stay
    /// as they were.
    cells: BTreeMap<String, String>,
    /// Even if its record changed since the file.
    #[serde(default)]
    confirmed: bool,
}

/// What a word means, for all the rows that have it and for the next files.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ImportLesson")]
pub struct Lesson {
    /// Title of the column.
    column: String,
    word: String,
    /// Key of a value of the list, or `true` and `false`.
    value: String,
}

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ImportRetry")]
pub struct Retry {
    /// Even those whose record changed since the file.
    #[serde(default)]
    pub confirmed: bool,
}

/// What became of a row that someone settled.
#[derive(Debug, Default, Serialize, TS)]
#[ts(export, rename = "ImportSettled")]
pub struct Settled {
    /// It is not among the refused ones any more.
    pub entered: bool,
    /// It looks like a record: someone has to say whether it is the same one.
    pub alike: bool,
    /// The one that it made or changed, if the person sees it.
    pub record: Option<Named>,
}

#[derive(sqlx::FromRow)]
struct Found {
    state: RowState,
    cells: Option<Json<Vec<Cell>>>,
    problems: Option<Json<Vec<Problem>>>,
    abandoned_by: Option<String>,
    settled_at: Option<DateTime<Utc>>,
}

/// What a run is settled with.
pub struct Settling<'a> {
    pub tables: &'static [Table],
    pub run: &'a Run,
    pub import: &'a Import,
    pub object: Option<&'a Object>,
}

impl<'a> Settling<'a> {
    pub fn of(
        tables: &'static [Table],
        (run, import, object): &'a (Run, Import, Option<Object>),
    ) -> Self {
        Self {
            tables,
            run,
            import,
            object: object.as_ref(),
        }
    }
}

impl Settling<'_> {
    /// What the import refuses as it is now, whatever the row.
    pub async fn trouble(&self, tx: &mut TenantTx) -> Result<Option<Error>> {
        match self.plan(tx).await {
            Ok(_) => Ok(None),
            Err(error) if error.reason().is_some() => Ok(Some(error)),
            Err(error) => Err(error),
        }
    }

    pub async fn plan(&self, tx: &mut TenantTx) -> Result<Plan> {
        let settings = self.import.settings();
        let object = &self.import.object;
        let plan = Plan::of(tx, self.tables, object, &settings, &self.run.headers).await?;
        if self.run.is_sent_by(tx.context()) {
            return Ok(plan);
        }
        let sight = self.sight(tx).await?;
        let columns = sight
            .moved(tx, &plan.object, &self.run.headers, &settings.columns)
            .await?;
        match columns.is_empty() {
            true => Ok(plan),
            false => Err(Error::conflict(Reason::MaskedColumnMoved { columns })),
        }
    }

    /// Nothing else is done with the files of this import until the end of the transaction.
    async fn check(&self, tx: &mut TenantTx) -> Result<()> {
        check_free(tx, self.import, None).await?;
        let off = self.run.off_settling(self.import, false);
        off.map_or(Ok(()), Err)
    }

    /// What people see of its rows.
    pub async fn sight(&self, tx: &mut TenantTx) -> Result<Sight> {
        sight(tx, self.run, self.import, self.object).await
    }

    async fn row(&self, tx: &mut TenantTx, number: i32, locked: bool) -> Result<Found> {
        let query = format!(
            "SELECT r.state, r.cells, r.problems, r.settled_at, m.name AS abandoned_by
             FROM imports.rows r LEFT JOIN kernel.members m ON r.abandoned_by = 'user:' || m.user_id
             WHERE r.run_id = $1 AND r.number = $2
                 AND r.state IN ('refused', 'retrying', 'abandoned') {}",
            if locked { "FOR UPDATE OF r" } else { "" }
        );
        let found: Option<Found> = sqlx::query_as(sqlx::AssertSqlSafe(query))
            .bind(self.run.id)
            .bind(number)
            .fetch_optional(tx.conn())
            .await?;
        match (found, locked) {
            (Some(found), false) => Ok(found),
            (Some(found), true) if found.state == RowState::Refused => Ok(found),
            (_, true) => Err(Error::conflict(Reason::RowSettled)),
            (None, false) => Err(Error::NotFound),
        }
    }

    /// Everything that a row had, and what can be done with it.
    pub async fn open(&self, tx: &mut TenantTx, number: i32, language: Language) -> Result<Opened> {
        let found = self.row(tx, number, false).await?;
        let emptied = found.cells.is_none();
        let mut rows = [Refused {
            number,
            cells: found.cells,
            problems: found.problems.unwrap_or_default(),
        }];
        let sight = self.sight(tx).await?;
        let seen = sight.apply(tx, self.object, &mut rows).await?;
        let [row] = rows;
        let problems: Vec<Problem> = row.problems.0;
        let told = |problem: &Problem| self.explained(problem, &seen, language);
        let cells = row.cells.map(|cells| cells.0).unwrap_or_default();
        let settings = self.import.settings();
        let mut columns = Vec::new();
        for (at, name) in self.run.headers.iter().enumerate() {
            let about = |problem: &&Problem| {
                let column = problem.column.as_ref();
                column.is_some_and(|column| same(column) == same(name))
            };
            let wrong: Vec<&Problem> = problems.iter().filter(about).collect();
            let hidden = sight.hides(at);
            let cell = cells.get(at).unwrap_or(&Cell::Empty);
            let mut used = settings.columns.iter();
            let column = used.find(|one| one.field.is_some() && same(&one.name) == same(name));
            let mut input = match column {
                Some(column) if !hidden => self.input(tx, column, cell, &wrong).await?,
                _ => None,
            };
            if let Some(word) = input.as_mut().and_then(|input| input.word.as_mut()) {
                word.others.retain(|other| *other != number);
                word.others.truncate(MOST_NAMED);
            }
            let form = input.as_ref().and_then(|input| input.form);
            columns.push(OpenedColumn {
                name: name.clone(),
                text: written(cell, form, language),
                hidden,
                masked: sight.masks(at),
                problems: wrong.into_iter().map(told).collect(),
                input,
            });
        }
        let without_column = problems.iter().filter(|problem| {
            let column = problem.column.as_ref();
            let mut headers = self.run.headers.iter();
            !column.is_some_and(|column| headers.any(|name| same(name) == same(column)))
        });
        Ok(Opened {
            number,
            state: found.state,
            emptied,
            abandoned_at: match found.state {
                RowState::Abandoned => found.settled_at,
                _ => None,
            },
            abandoned_by: found.abandoned_by,
            // A column that the file does not have is told with its name.
            problems: without_column
                .map(|problem| Explained {
                    text: problem.text(language),
                    ..told(problem)
                })
                .collect(),
            actions: match found.state {
                RowState::Refused if !self.run.trial => self.actions(tx, emptied, &columns).await?,
                _ => Vec::new(),
            },
            columns,
        })
    }

    /// The cells of a row, when nothing in them is to correct.
    pub fn columns_told(
        &self,
        sight: &Sight,
        cells: &[Cell],
        language: Language,
    ) -> Vec<OpenedColumn> {
        let headers = self.run.headers.iter().enumerate();
        let columns = headers.map(|(at, name)| {
            let mut used = self.run.settings.columns.iter();
            let column = used.find(|one| same(&one.name) == same(name));
            let cell = cells.get(at).unwrap_or(&Cell::Empty);
            OpenedColumn {
                name: name.clone(),
                text: written(cell, column.and_then(|column| column.form), language),
                hidden: sight.hides(at),
                masked: sight.masks(at),
                problems: Vec::new(),
                input: None,
            }
        });
        columns.collect()
    }

    fn explained(
        &self,
        problem: &Problem,
        seen: &HashMap<Uuid, String>,
        language: Language,
    ) -> Explained {
        let own = self.object.map(|object| object.table().target);
        let records = problem.records().filter_map(|(target, id)| {
            Some(RecordTold {
                target: target.or(own)?.to_owned(),
                id,
                name: seen.get(&id)?.clone(),
            })
        });
        Explained {
            text: problem.why(language),
            records: records.collect(),
        }
    }

    async fn actions(
        &self,
        tx: &mut TenantTx,
        emptied: bool,
        columns: &[OpenedColumn],
    ) -> Result<Vec<Action<RowAction>>> {
        let busy = check_free(tx, self.import, None).await.is_err();
        let off = self.run.off_settling(self.import, busy);
        let abandon = Action::new(RowAction::Abandon, ABANDON, off.as_ref());
        let off = match off {
            Some(off) => Some(off),
            None if emptied => Some(Error::conflict(Reason::RowEmptied)),
            None => self.trouble(tx).await?,
        };
        let mut actions = vec![abandon];
        let mut inputs = columns.iter().filter_map(|column| column.input.as_ref());
        if inputs.any(|input| input.word.is_some()) {
            actions.push(Action::new(RowAction::Learn, LEARN, off.as_ref()));
        }
        actions.push(Action::new(RowAction::Correct, CORRECT, off.as_ref()));
        Ok(actions)
    }

    /// How a cell is corrected. `None` when its field is not there any more.
    async fn input(
        &self,
        tx: &mut TenantTx,
        column: &Column,
        cell: &Cell,
        wrong: &[&Problem],
    ) -> Result<Option<Input>> {
        let name = column.field.as_deref().unwrap_or_default();
        let slot = self.object.and_then(|object| object.slot(name));
        let Some(slot) = slot else {
            return Ok(None);
        };
        let words = match slot.kind {
            FieldType::List | FieldType::Boolean => {
                Some(slots::words_of(tx, slot, &column.words).await?)
            }
            _ => None,
        };
        let word = match wrong.iter().find_map(|problem| problem.word()) {
            Some(word) if words.is_some() => {
                let having = self.having(tx, &column.name, word).await?;
                let others = having.rows(tx, self.run.id).await?;
                let (rows, numbers) = others;
                Some(WordToLearn {
                    word: word.to_owned(),
                    list: match &slot.choices {
                        slots::Choices::List(list) => Some(list.clone()),
                        _ => None,
                    },
                    rows,
                    others: numbers,
                })
            }
            _ => None,
        };
        Ok(Some(Input {
            field_type: slot.kind,
            form: column.form,
            choices: slots::choices(tx, slot).await?,
            chosen: words.as_ref().and_then(|words| meant(words, cell)),
            word,
        }))
    }

    /// The rows that wait because of a word, however each of them writes it.
    async fn having(&self, tx: &mut TenantTx, column: &str, word: &str) -> Result<Having> {
        let all: Vec<(String, String)> = sqlx::query_as(
            "SELECT DISTINCT p ->> 'column', p -> 'refusal' ->> 'value'
             FROM imports.rows r, jsonb_array_elements(r.problems) p
             WHERE r.run_id = $1 AND r.state = 'refused' AND r.cells IS NOT NULL
                 AND p -> 'refusal' ->> 'reason' = ANY ($2)
                 AND p ->> 'column' IS NOT NULL AND p -> 'refusal' ->> 'value' IS NOT NULL",
        )
        .bind(self.run.id)
        .bind(WORDS)
        .fetch_all(tx.conn())
        .await?;
        let all = all.into_iter();
        let (columns, words) = all
            .filter(|(title, one)| same(title) == same(column) && plain(one) == plain(word))
            .unzip();
        Ok(Having { columns, words })
    }

    /// Tries a row again with what someone corrected in it, while they wait.
    pub async fn correct(
        &self,
        tx: &mut TenantTx,
        number: i32,
        correction: Correction,
    ) -> Result<Settled> {
        self.check(tx).await?;
        let found = self.row(tx, number, true).await?;
        let Some(Json(mut cells)) = found.cells else {
            return Err(Error::conflict(Reason::RowEmptied));
        };
        cells.resize(self.run.headers.len(), Cell::Empty);
        let mut plan = self.plan(tx).await?;
        let settings = self.import.settings();
        let sight = self.sight(tx).await?;
        for (title, text) in correction.cells {
            let (at, cell) = self
                .corrected(tx, &settings.columns, &title, text, number)
                .await
                .map_err(|error| error.on(format!("cells.{title}")))?;
            // What is only told in part comes back as it was told: the file has the whole of it.
            let told = sight.told(at, cells[at].clone());
            if !(sight.masks(at) && told.told() == cell.told()) {
                cells[at] = cell;
            }
        }
        let pass = Pass {
            run: self.run.id,
            trial: false,
            asks: true,
            again: Some(Again {
                cause: self.run.cause.unwrap_or_default(),
                anyway: correction.confirmed,
            }),
        };
        let outcome =
            work::settle(tx, &mut plan, &pass, &ToDo::new(number, cells), "refused").await?;
        if let Outcome::Refused(problems) = &outcome
            && let [problem] = &problems[..]
            && problem.reason() == "changed_since_file"
        {
            let record = problem.refusal.get("record");
            let name = record.and_then(|record| record.get("name")?.as_str());
            return Err(Error::conflict(Reason::ConfirmChanged {
                record: name.map(str::to_owned),
            }));
        }
        self.settled(tx, &plan, &outcome).await
    }

    pub async fn settled(
        &self,
        tx: &mut TenantTx,
        plan: &Plan,
        outcome: &Outcome,
    ) -> Result<Settled> {
        let record = match (outcome.record(), plan.object.record()) {
            (Some(id), Some(record)) => {
                let mut names = crm_schemas::record_names(tx, record, &[id]).await?;
                names.remove(&id).map(|name| Named { id, name })
            }
            _ => None,
        };
        Ok(Settled {
            // A trial only says what it would do.
            entered: outcome.record().is_some() && !self.run.trial,
            alike: matches!(outcome, Outcome::Alike),
            record,
        })
    }

    /// Where a corrected cell is, and what it has now.
    async fn corrected(
        &self,
        tx: &mut TenantTx,
        columns: &[Column],
        title: &str,
        text: String,
        row: i32,
    ) -> Result<(usize, Cell)> {
        let mut headers = self.run.headers.iter();
        let at = headers.position(|name| same(name) == same(title));
        let mut used = columns.iter();
        let column = used.find(|one| one.field.is_some() && same(&one.name) == same(title));
        let (Some(at), Some(column)) = (at, column) else {
            let name = title.to_owned();
            return Err(Error::invalid(Reason::ColumnNotUsed { name }));
        };
        if text.encode_utf16().count() > MAX_CELL {
            let row = u32::try_from(row).unwrap_or_default();
            return Err(Error::invalid(Reason::CellTooLong { row, max: MAX_CELL }));
        }
        let name = column.field.as_deref().unwrap_or_default();
        let Some(slot) = self.object.and_then(|object| object.slot(name)) else {
            return Ok((at, Cell::text(text)));
        };
        let cell = match slot.kind {
            FieldType::Boolean if text == "true" => Cell::Boolean(true),
            FieldType::Boolean if text == "false" => Cell::Boolean(false),
            FieldType::List => {
                let words = slots::words_of(tx, slot, &column.words).await?;
                let choices = slots::choices(tx, slot).await?;
                let mut choices = choices.into_iter();
                let chosen = choices.find(|choice| choice.key == text);
                let name = chosen.and_then(|choice| readable(&words, &choice));
                Cell::text(name.unwrap_or(text))
            }
            _ => Cell::text(text),
        };
        Ok((at, cell))
    }

    /// It is not refused any more, but it stays in the list of those that were given up.
    pub async fn abandon(&self, tx: &mut TenantTx, ctx: &Context, number: i32) -> Result<()> {
        self.check(tx).await?;
        self.row(tx, number, true).await?;
        sqlx::query(
            "UPDATE imports.rows SET state = 'abandoned', abandoned_by = $3, settled_at = now()
             WHERE run_id = $1 AND number = $2",
        )
        .bind(self.run.id)
        .bind(number)
        .bind(ctx.actor())
        .execute(tx.conn())
        .await?;
        sqlx::query(
            "UPDATE imports.runs SET refused = refused - 1, abandoned = abandoned + 1
             WHERE id = $1",
        )
        .bind(self.run.id)
        .execute(tx.conn())
        .await?;
        Ok(())
    }

    /// Says once what a word means: the import knows it from now on, and the rows that wait
    /// because of it are tried again.
    pub async fn learn(&self, tx: &mut TenantTx, ctx: &Context, lesson: Lesson) -> Result<()> {
        self.check(tx).await?;
        let object = self.object;
        let object = object.ok_or_else(|| Error::conflict(Reason::ObjectGone))?;
        let Lesson {
            column,
            word,
            value,
        } = lesson;
        let having = self.having(tx, &column, &word).await?;
        let import = self.import.clone();
        let import = store::learn(tx, object, import, &column, (&word, &value)).await?;
        let now = Settling {
            import: &import,
            ..*self
        };
        now.start(tx, ctx, Some(having), false).await
    }

    /// Tries all those that wait again.
    pub async fn retry(&self, tx: &mut TenantTx, ctx: &Context, retry: Retry) -> Result<()> {
        self.check(tx).await?;
        self.start(tx, ctx, None, retry.confirmed).await
    }

    async fn start(
        &self,
        tx: &mut TenantTx,
        ctx: &Context,
        having: Option<Having>,
        anyway: bool,
    ) -> Result<()> {
        // What would stop it at once is told at once.
        self.plan(tx).await?;
        let Having { columns, words } = having.clone().unwrap_or_default();
        let asked = sqlx::query(
            "UPDATE imports.rows r SET state = 'retrying'
             WHERE r.run_id = $1 AND r.state = 'refused' AND r.cells IS NOT NULL
                 AND ($2 OR EXISTS (
                     SELECT FROM jsonb_array_elements(r.problems) p
                     WHERE p ->> 'column' = ANY ($3) AND p -> 'refusal' ->> 'value' = ANY ($4)
                         AND p -> 'refusal' ->> 'reason' = ANY ($5)))",
        )
        .bind(self.run.id)
        .bind(having.is_none())
        .bind(columns)
        .bind(words)
        .bind(WORDS)
        .execute(tx.conn())
        .await?;
        let asked = usize::try_from(asked.rows_affected()).unwrap_or(usize::MAX);
        if asked == 0 {
            let reason = match self.run.refused {
                0 => Reason::NothingRefused,
                _ if having.is_some() => Reason::RowSettled,
                _ => Reason::RowsGone,
            };
            return Err(Error::conflict(reason));
        }
        self.launch(tx, ctx, asked, anyway).await
    }

    /// The rows that are marked go on by themselves, as whoever asks.
    pub async fn launch(
        &self,
        tx: &mut TenantTx,
        ctx: &Context,
        asked: usize,
        anyway: bool,
    ) -> Result<()> {
        sqlx::query(
            "UPDATE imports.runs SET retrying = true, retried = $2, retried_entered = 0,
                 retried_refused = 0, retried_alike = 0, retried_anyway = $3,
                 retried_at = now(), retried_by = $4, retried_with = $5, retry_stopped = NULL,
                 settings = $6, version = $7, worked_at = now()
             WHERE id = $1",
        )
        .bind(self.run.id)
        .bind(i32::try_from(asked).unwrap_or(i32::MAX))
        .bind(anyway)
        .bind(ctx.actor())
        .bind(ctx.connection())
        .bind(Json(self.import.settings()))
        .bind(self.import.version)
        .execute(tx.conn())
        .await?;
        Ok(())
    }
}

/// Where the columns of the file went, then where they go now.
pub async fn sight(
    tx: &mut TenantTx,
    run: &Run,
    import: &Import,
    object: Option<&Object>,
) -> Result<Sight> {
    let now = import.settings();
    let columns = run.settings.columns.iter().chain(&now.columns);
    Sight::of(tx, object, &run.headers, columns).await
}

/// As the rows write a word, and the title of its column.
#[derive(Clone, Default)]
struct Having {
    columns: Vec<String>,
    words: Vec<String>,
}

impl Having {
    /// How many rows, and the numbers of the first ones.
    async fn rows(&self, tx: &mut TenantTx, run: Uuid) -> Result<(i64, Vec<i32>)> {
        Ok(sqlx::query_as(
            "SELECT count(*), COALESCE((array_agg(r.number ORDER BY r.number))[1:$5], '{}')
             FROM imports.rows r
             WHERE r.run_id = $1 AND r.state = 'refused' AND r.cells IS NOT NULL AND EXISTS (
                 SELECT FROM jsonb_array_elements(r.problems) p
                 WHERE p ->> 'column' = ANY ($2) AND p -> 'refusal' ->> 'value' = ANY ($3)
                     AND p -> 'refusal' ->> 'reason' = ANY ($4))",
        )
        .bind(run)
        .bind(&self.columns)
        .bind(&self.words)
        .bind(WORDS)
        .bind(i32::try_from(MOST_NAMED + 1).unwrap_or_default())
        .fetch_one(tx.conn())
        .await?)
    }
}

/// What a cell means already: the key of a value, or `true` and `false`.
fn meant(words: &Words, cell: &Cell) -> Option<String> {
    match cell {
        Cell::Boolean(value) => Some(value.to_string()),
        Cell::Empty => None,
        _ => words.find(&cell.told()).map(str::to_owned),
    }
}

/// A name of a value that means it and nothing else: what people read in the file.
fn readable(words: &Words, choice: &Choice) -> Option<String> {
    let labels: &Labels = &choice.labels;
    let mut names = labels.iter().map(|(_, name)| name);
    let name = names.find(|name| words.find(name) == Some(&choice.key))?;
    Some(name.to_owned())
}

/// A cell as the file writes it, or as its column does when the spreadsheet knows what it is:
/// what someone corrects there is read in the same form.
fn written(cell: &Cell, form: Option<Form>, language: Language) -> String {
    let usual = match language {
        Language::En => Form::Point,
        _ => Form::Comma,
    };
    match cell {
        Cell::Number(_) => match form.unwrap_or(usual) {
            Form::Point => cell.told(),
            _ => cell.told().replace('.', ","),
        },
        Cell::Day { day } => day.format(day_form(form)).to_string(),
        Cell::Moment { moment } => {
            let time = moment.format("%H:%M");
            format!("{} {time}", moment.format(day_form(form)))
        }
        _ => cell.told(),
    }
}

fn day_form(form: Option<Form>) -> &'static str {
    match form {
        Some(Form::MonthDayYear) => "%m/%d/%Y",
        Some(Form::YearMonthDay) => "%Y-%m-%d",
        _ => "%d/%m/%Y",
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;
    use crate::convert;

    #[test]
    fn a_cell_is_corrected_as_it_is_shown() {
        let day = NaiveDate::from_ymd_opt(2027, 1, 3).unwrap();
        let day = Cell::Day { day };
        for (form, shown) in [
            (Form::DayMonthYear, "03/01/2027"),
            (Form::MonthDayYear, "01/03/2027"),
            (Form::YearMonthDay, "2027-01-03"),
        ] {
            let text = written(&day, Some(form), Language::Fr);
            assert_eq!(text, shown);
            let read = convert::date(&Cell::text(text), form).unwrap();
            assert_eq!(read, "2027-01-03");
        }
        for (form, shown) in [(Form::Comma, "1249,9"), (Form::Point, "1249.9")] {
            let text = written(&Cell::Number(1249.9), Some(form), Language::Fr);
            assert_eq!(text, shown);
            let read = convert::number(&Cell::text(text), form).unwrap();
            assert_eq!(read, 1249.9);
        }
        let text = written(&Cell::text(" Jardin "), None, Language::Fr);
        assert_eq!(text, "Jardin");
        // Nothing says how a column that is not imported is written.
        let number = Cell::Number(1.5);
        assert_eq!(written(&number, None, Language::En), "1.5");
        assert_eq!(written(&number, None, Language::De), "1,5");
    }

    #[test]
    fn a_choice_is_written_with_a_name_that_means_it() {
        let labels = Labels::in_every_language;
        let choice = |key: &str, name: &str| Choice {
            key: key.to_owned(),
            labels: labels(name),
        };
        let values = [
            ("outdoor", vec!["Extérieur"], false),
            ("other", vec!["Extérieur"], false),
        ];
        let words = Words::of_list(values.into_iter(), &BTreeMap::new());
        let outdoor = readable(&words, &choice("outdoor", "Extérieur"));
        assert_eq!(outdoor.as_deref(), Some("Extérieur"));
        // Another value has the same name: only its key tells it.
        assert_eq!(readable(&words, &choice("other", "Extérieur")), None);
        assert_eq!(meant(&words, &Cell::text("extérieur")).unwrap(), "outdoor");
        assert_eq!(meant(&words, &Cell::text("Jardin")), None);
    }
}
