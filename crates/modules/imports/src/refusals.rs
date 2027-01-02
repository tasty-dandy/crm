//! The rows that were refused, as each person sees them: by pages, by what is wrong with them,
//! and in a file to correct and to send again. It has the same columns, and what is wrong with
//! each row in one more.

use std::collections::{BTreeMap, HashMap, HashSet};

use crm_kernel::culture::{Language, Names};
use crm_kernel::masks::mask;
use crm_kernel::{Error, Result, TenantTx};
use crm_schemas::FieldType;
use rust_xlsxwriter::{Format, Workbook, XlsxError};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::cell::Cell;
use crate::file::{MAX_CELL, same};
use crate::model::{Column, Object, Target};
use crate::problem::Problem;

/// Formats that each spreadsheet shows in the way of its country.
const DAY: u8 = 14;
const MOMENT: u8 = 22;

const REASON: Names = Names::new("Raison", "Reason", "Motivo", "Grund", "Motivo");

/// What tells the rows that are wrong in the same way: the column, and the reason. A rule of
/// the company is a reason of its own.
const GROUP: &str = "md5(jsonb_build_array(
    p -> 'column', p -> 'refusal' -> 'reason', p -> 'refusal' -> 'rules')::text)";

/// The text of the cells of a row, but for the columns at these places.
pub const CELLS: &str = "(SELECT string_agg(CASE jsonb_typeof(c.cell)
        WHEN 'object' THEN (SELECT value FROM jsonb_each_text(c.cell))
        ELSE c.cell #>> '{}' END, ' | ')
    FROM jsonb_array_elements(r.cells) WITH ORDINALITY c (cell, rank)
    WHERE c.rank <> ALL ({HIDDEN}))";

/// Some of the refused rows of a run.
const ASKED: &str = "FROM imports.rows r
    WHERE r.run_id = $1 AND r.state = ANY ($2)
        AND ($3::text IS NULL OR EXISTS (
            SELECT FROM jsonb_array_elements(r.problems) p WHERE {GROUP} = $3))
        AND ($4::text IS NULL OR r.number::text = btrim($4) OR strpos(
            schemas.plain_label({CELLS}), schemas.plain_label($4)) > 0)";

/// Which of them are asked for.
#[derive(Debug, Default, Deserialize)]
pub struct Asked {
    /// The key of a [`Group`].
    group: Option<String>,
    /// A text that one of their cells has, or their number.
    search: Option<String>,
    /// Those that were given up, instead of those that wait.
    #[serde(default)]
    abandoned: bool,
}

impl Asked {
    fn states(&self) -> &'static [&'static str] {
        match self.abandoned {
            true => &["abandoned"],
            false => &["refused", "retrying"],
        }
    }

    fn search(&self) -> Option<&str> {
        self.search
            .as_deref()
            .filter(|text| !text.trim().is_empty())
    }
}

/// The rows that are wrong in the same way.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ImportRefusalGroup")]
pub struct Group {
    pub key: String,
    pub reason: String,
    /// For people, once for all of them.
    pub text: String,
    pub rows: i64,
}

#[derive(Debug, sqlx::FromRow)]
pub struct Refused {
    pub number: i32,
    /// `None` once it is no longer kept.
    pub cells: Option<Json<Vec<Cell>>>,
    pub problems: Json<Vec<Problem>>,
}

impl Refused {
    pub fn texts(&self, language: Language) -> Vec<String> {
        let problems = self.problems.iter();
        problems.map(|problem| problem.text(language)).collect()
    }
}

/// Whether a column of a file is the one that says what is wrong, in any language.
pub fn is_reasons(title: &str) -> bool {
    let title = same(title);
    let base = title.split(" (").next().unwrap_or_default();
    let mut names = Language::ALL.into_iter().map(|one| REASON.get(one));
    names.any(|name| same(name) == base)
}

fn asked() -> String {
    let cells = CELLS.replace("{HIDDEN}", "$5");
    ASKED.replace("{GROUP}", GROUP).replace("{CELLS}", &cells)
}

pub async fn page(
    tx: &mut TenantTx,
    run: Uuid,
    asked_for: &Asked,
    sight: &Sight,
    (limit, offset): (i64, i64),
) -> Result<Vec<Refused>> {
    let query = format!(
        "SELECT r.number, r.cells, r.problems {} ORDER BY r.number LIMIT $6 OFFSET $7",
        asked()
    );
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(run)
        .bind(asked_for.states())
        .bind(&asked_for.group)
        .bind(asked_for.search())
        .bind(sight.ranks())
        .bind(limit)
        .bind(offset)
        .fetch_all(tx.conn())
        .await?)
}

pub async fn count(tx: &mut TenantTx, run: Uuid, asked_for: &Asked, sight: &Sight) -> Result<i64> {
    let query = format!("SELECT count(*) {}", asked());
    Ok(sqlx::query_scalar(sqlx::AssertSqlSafe(query))
        .bind(run)
        .bind(asked_for.states())
        .bind(&asked_for.group)
        .bind(asked_for.search())
        .bind(sight.ranks())
        .fetch_one(tx.conn())
        .await?)
}

/// What is wrong with those that wait, the most frequent first.
pub async fn groups(tx: &mut TenantTx, run: Uuid, language: Language) -> Result<Vec<Group>> {
    let query = format!(
        "SELECT {GROUP} AS key, p ->> 'column', p -> 'refusal' ->> 'reason',
             p -> 'refusal' -> 'rules', count(DISTINCT r.number) AS rows
         FROM imports.rows r, jsonb_array_elements(r.problems) p
         WHERE r.run_id = $1 AND r.state IN ('refused', 'retrying')
         GROUP BY 1, 2, 3, 4 ORDER BY rows DESC, min(r.number), 1"
    );
    type Found = (String, Option<String>, String, Option<Value>, i64);
    let found: Vec<Found> = sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(run)
        .fetch_all(tx.conn())
        .await?;
    let found = found.into_iter().map(|(key, column, reason, rules, rows)| {
        let alone = match rules {
            Some(rules) => json!({ "reason": &reason, "rules": rules }),
            None => json!({ "reason": &reason }),
        };
        let text = Problem::new(column.as_deref(), alone).text(language);
        Group {
            key,
            reason,
            text,
            rows,
        }
    });
    Ok(found.collect())
}

/// What a person does not see of the rows of a run.
pub struct Sight {
    /// Places of these columns.
    hidden: HashSet<usize>,
    /// Their titles.
    titles: HashSet<String>,
    /// Those that are only told in part, as everywhere: how much, by title then by place.
    masked: HashMap<String, usize>,
    masks: HashMap<usize, usize>,
}

impl Sight {
    /// `columns`: where those of the file went, then where they go now.
    pub async fn of(
        tx: &mut TenantTx,
        object: Option<&Object>,
        headers: &[String],
        columns: impl Iterator<Item = &Column>,
    ) -> Result<Self> {
        let mut titles = HashSet::new();
        let known = match object {
            Some(object) => object.masked(tx).await?,
            None => HashMap::new(),
        };
        let mut masked = HashMap::new();
        for column in columns {
            let Some(field) = &column.field else { continue };
            if let Some(shown) = known.get(field) {
                let least = masked.entry(same(&column.name)).or_insert(*shown);
                *least = (*least).min(*shown);
            }
            let seen = match object.map(|object| (object, object.target(field))) {
                Some((object, Some(Target::Field(field)))) => {
                    // Everyone sees who is in the company, and its teams.
                    let linked = field.field_type == FieldType::Link && field.names().is_none();
                    !linked || object.linked(tx, field).await?.is_some()
                }
                Some((_, Some(Target::Name))) => true,
                // Nobody knows any more where it led to.
                Some((_, None)) => column.by.is_none(),
                None => false,
            };
            if !seen {
                titles.insert(same(&column.name));
            }
        }
        let places = headers.iter().enumerate();
        let masks = places.clone();
        let masks = masks.filter_map(|(at, title)| Some((at, *masked.get(&same(title))?)));
        // Without the object, nobody can say who sees what its rows hold.
        let hidden = places.filter(|(_, title)| object.is_none() || titles.contains(&same(title)));
        Ok(Self {
            hidden: hidden.map(|(at, _)| at).collect(),
            titles,
            masks: masks.collect(),
            masked,
        })
    }

    pub fn hides(&self, at: usize) -> bool {
        self.hidden.contains(&at)
    }

    /// Whether only the end of what this column has is told.
    pub fn masks(&self, at: usize) -> bool {
        self.masks.contains_key(&at)
    }

    /// What is told of a cell.
    pub fn told(&self, at: usize, cell: Cell) -> Cell {
        if self.hides(at) {
            return Cell::Empty;
        }
        match self.masks.get(&at) {
            Some(shown) if !cell.is_empty() => Cell::text(mask(cell.told().trim(), *shown)),
            _ => cell,
        }
    }

    /// The columns that are only told in part, and do not go any more to a field that is too:
    /// another one would show what they have.
    pub async fn moved(
        &self,
        tx: &mut TenantTx,
        object: &Object,
        headers: &[String],
        now: &[Column],
    ) -> Result<Vec<String>> {
        if self.masks.is_empty() {
            return Ok(Vec::new());
        }
        let known = object.masked(tx).await?;
        let stays = |title: &String| {
            let mut now = now.iter();
            let column = now.find(|column| same(&column.name) == same(title));
            let field = column.and_then(|column| column.field.as_ref());
            field.is_some_and(|field| known.contains_key(field))
        };
        let columns = headers.iter().enumerate();
        let moved = columns.filter(|(at, title)| self.masks(*at) && !stays(title));
        Ok(moved.map(|(_, title)| title.clone()).collect())
    }

    /// The ones that are not searched, as the database counts them: nobody finds a value that
    /// they do not see.
    pub fn ranks(&self) -> Vec<i64> {
        let ranks = self
            .hidden
            .iter()
            .chain(self.masks.keys())
            .filter_map(|at| i64::try_from(at + 1).ok());
        ranks.collect()
    }

    /// Takes away from these rows what the person does not see, and gives the names that the
    /// others have now.
    pub async fn apply(
        &self,
        tx: &mut TenantTx,
        object: Option<&Object>,
        rows: &mut [Refused],
    ) -> Result<HashMap<Uuid, String>> {
        let mut asked: BTreeMap<Option<String>, Vec<Uuid>> = BTreeMap::new();
        for problem in rows.iter().flat_map(|row| row.problems.iter()) {
            for (target, id) in problem.records() {
                asked.entry(target.map(str::to_owned)).or_default().push(id);
            }
        }
        let mut seen = HashMap::new();
        for (target, mut ids) in asked {
            ids.sort();
            ids.dedup();
            let record = object.and_then(|object| match &target {
                None => object.record(),
                Some(target) => object.records.iter().find(|record| {
                    let properties = record.object.properties;
                    properties.is_some_and(|properties| properties.target == *target)
                }),
            });
            if let Some(record) = record {
                seen.extend(crm_schemas::record_names(tx, record, &ids).await?);
            }
        }
        for row in rows {
            for problem in &mut row.problems.0 {
                problem.without_hidden(&seen);
                let column = problem.column.as_ref();
                if column.is_some_and(|title| {
                    let title = same(title);
                    self.titles.contains(&title) || self.masked.contains_key(&title)
                }) {
                    problem.without_value();
                }
            }
            let cells = row.cells.iter_mut().flat_map(|cells| cells.iter_mut());
            for (at, cell) in cells.enumerate() {
                *cell = self.told(at, std::mem::replace(cell, Cell::Empty));
            }
        }
        Ok(seen)
    }
}

/// It takes a while: not to be done where others wait.
pub fn file(headers: &[String], rows: &[Refused], language: Language) -> Result<Vec<u8>> {
    written(headers, rows, language)
        .map_err(|error| Error::Internal(format!("no spreadsheet: {error}")))
}

/// Texts are written as texts: one that starts like a formula never becomes one.
fn written(
    headers: &[String],
    rows: &[Refused],
    language: Language,
) -> std::result::Result<Vec<u8>, XlsxError> {
    let mut book = Workbook::new();
    let day = Format::new().set_num_format_index(DAY);
    let moment = Format::new().set_num_format_index(MOMENT);
    let title = Format::new().set_bold();
    let sheet = book.add_worksheet();
    sheet.set_freeze_panes(1, 0)?;
    for (column, name) in (0..).zip(headers) {
        sheet.write_string_with_format(0, column, cut(name), &title)?;
    }
    let last = u16::try_from(headers.len()).unwrap_or(u16::MAX);
    let mut reason = REASON.get(language).to_owned();
    let mut rank = 2;
    while headers.iter().any(|name| same(name) == same(&reason)) {
        reason = format!("{} ({rank})", REASON.get(language));
        rank += 1;
    }
    sheet.write_string_with_format(0, last, reason, &title)?;
    for (row, refused) in (1..).zip(rows) {
        let cells = refused.cells.iter().flat_map(|cells| cells.iter());
        for (column, cell) in (0..last).zip(cells) {
            match cell {
                Cell::Empty => {}
                Cell::Boolean(value) => {
                    sheet.write_boolean(row, column, *value)?;
                }
                Cell::Number(value) => {
                    sheet.write_number(row, column, *value)?;
                }
                Cell::Text(text) => {
                    sheet.write_string(row, column, cut(text))?;
                }
                // No spreadsheet knows a day before 1900.
                Cell::Day { day: at } => {
                    if sheet.write_date_with_format(row, column, at, &day).is_err() {
                        sheet.write_string(row, column, at.to_string())?;
                    }
                }
                Cell::Moment { moment: at } => {
                    let done = sheet.write_datetime_with_format(row, column, at, &moment);
                    if done.is_err() {
                        sheet.write_string(row, column, cell.told())?;
                    }
                }
                Cell::Fault { fault } => {
                    sheet.write_string(row, column, cut(fault))?;
                }
            }
        }
        sheet.write_string(row, last, cut(&refused.texts(language).join("\n")))?;
    }
    sheet.autofit();
    book.save_to_buffer()
}

fn cut(text: &str) -> String {
    let mut left = MAX_CELL;
    let kept = text.chars().take_while(|one| {
        let fits = one.len_utf16() <= left;
        left = left.saturating_sub(one.len_utf16());
        fits
    });
    kept.collect()
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;
    use crate::file;
    use crate::problem::Wrong;

    #[test]
    fn the_file_comes_back_as_it_was() {
        let day = NaiveDate::from_ymd_opt(2026, 1, 31).unwrap();
        let cells = vec![
            Cell::text("=1+1"),
            Cell::text("@SUM(A1)"),
            Cell::Number(12.5),
            Cell::Day { day },
            Cell::Boolean(true),
            Cell::Empty,
        ];
        let value = "Jardin".to_owned();
        let problems = vec![
            Problem::new(Some("Catégorie"), Wrong::UnknownWord { value }),
            crate::problem::required("F"),
        ];
        let refused = Refused {
            number: 12,
            cells: Some(Json(cells.clone())),
            problems: Json(problems),
        };
        let headers = ["A", "B", "C", "D", "E", "F"].map(str::to_owned);
        let bytes = super::file(&headers, &[refused], Language::Fr).unwrap();
        let read = file::read(&bytes, None).unwrap();
        assert_eq!(read.headers[..6], headers);
        assert_eq!(read.headers[6], "Raison");
        assert_eq!(read.rows[0].cells[..6], cells);
        let why = "Catégorie : « Jardin » n'est pas dans la liste\nF : à remplir";
        assert_eq!(read.rows[0].cells[6], Cell::text(why));
    }

    #[test]
    fn the_column_of_the_reasons_is_known_in_every_language() {
        for title in ["Raison", "reason", "Motivo", "Grund", "Raison (2)"] {
            assert!(is_reasons(title), "{title}");
        }
        assert!(!is_reasons("Raison sociale"));
    }
}
