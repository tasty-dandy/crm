//! The rows that were refused, in a file to correct and to send again: the same columns, and
//! what is wrong with each row in one more.

use crm_kernel::culture::{Language, Names};
use crm_kernel::{Error, Result, TenantTx};
use rust_xlsxwriter::{Format, Workbook, XlsxError};
use sqlx::types::Json;
use uuid::Uuid;

use crate::cell::Cell;
use crate::file::{MAX_CELL, same};
use crate::problem::Problem;

/// Formats that each spreadsheet shows in the way of its country.
const DAY: u8 = 14;
const MOMENT: u8 = 22;

const REASON: Names = Names::new("Raison", "Reason", "Motivo", "Grund", "Motivo");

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

pub async fn page(tx: &mut TenantTx, run: Uuid, limit: i64, offset: i64) -> Result<Vec<Refused>> {
    Ok(sqlx::query_as(
        "SELECT number, cells, problems FROM imports.rows
         WHERE run_id = $1 AND state = 'refused' ORDER BY number LIMIT $2 OFFSET $3",
    )
    .bind(run)
    .bind(limit)
    .bind(offset)
    .fetch_all(tx.conn())
    .await?)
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
