//! Lines as the file of a spreadsheet: days and numbers that can be calculated with, and
//! texts that are never taken for a formula.

use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use crm_kernel::culture::{Language, Names};
use crm_kernel::views::{Column, Kind, Line};
use crm_kernel::{Error, Result};
use rust_xlsxwriter::{Format, Workbook, Worksheet, XlsxError};
use serde_json::Value;

use crate::teller::Teller;

/// Formats that each spreadsheet shows in the way of its country.
const DAY: u8 = 14;
const MOMENT: u8 = 22;
/// What a cell can hold, and the name of a sheet.
const LONGEST_TEXT: usize = 32_767;
const LONGEST_NAME: usize = 31;
/// So that nobody takes what was cut for the whole.
const CUT: &str = " […]";

pub const YES: Names = Names::new("Oui", "Yes", "Sí", "Ja", "Sì");
pub const NO: Names = Names::new("Non", "No", "No", "Nein", "No");

#[derive(Debug, PartialEq)]
pub enum Cell {
    Empty,
    Text(String),
    Number(f64),
    Day(NaiveDate),
    Moment(NaiveDateTime),
}

/// The titles, then the cells of each line. `at`: what the clocks show at this moment.
pub fn cells(
    teller: &Teller,
    columns: &[Column],
    lines: &[Line],
    at: impl Fn(DateTime<Utc>) -> NaiveDateTime,
) -> Vec<Vec<Cell>> {
    let titles = columns
        .iter()
        .map(|column| text(teller.words.text(&column.labels)));
    let lines = lines.iter().map(|line| {
        let cells = columns.iter().map(|column| {
            let value = line.values.get(&column.key).unwrap_or(&Value::Null);
            let told = teller.tell(column, value);
            cell(column, &told, teller.words.language, &at)
        });
        cells.collect()
    });
    std::iter::once(titles.collect()).chain(lines).collect()
}

fn text(text: String) -> Cell {
    match text.is_empty() {
        true => Cell::Empty,
        false => Cell::Text(text),
    }
}

/// `told`: see [`Teller::tell`].
fn cell(
    column: &Column,
    told: &Value,
    language: Language,
    at: &impl Fn(DateTime<Utc>) -> NaiveDateTime,
) -> Cell {
    if !column.many {
        let found = match column.kind {
            Kind::Number => told.as_f64().map(Cell::Number),
            Kind::Date => day(told).map(Cell::Day),
            Kind::Moment => moment(told).map(|moment| Cell::Moment(at(moment))),
            _ => None,
        };
        if let Some(found) = found {
            return found;
        }
    }
    text(words(column, told, language, at))
}

fn day(told: &Value) -> Option<NaiveDate> {
    told.as_str()?.parse().ok()
}

fn moment(told: &Value) -> Option<DateTime<Utc>> {
    told.as_str()?.parse().ok()
}

/// Several values in the same cell, or a single one.
pub fn words(
    column: &Column,
    told: &Value,
    language: Language,
    at: &impl Fn(DateTime<Utc>) -> NaiveDateTime,
) -> String {
    let one = |told: &Value| match (&column.kind, told) {
        (_, Value::Null) => String::new(),
        (_, Value::Bool(yes)) => if *yes { YES } else { NO }.get(language).to_owned(),
        (Kind::Group(columns), Value::Object(values)) => {
            let inner = columns.iter().filter_map(|column| {
                let words = words(column, values.get(&column.key)?, language, at);
                (!words.is_empty()).then_some(words)
            });
            inner.collect::<Vec<_>>().join(" – ")
        }
        (Kind::Moment, _) => moment(told)
            .map(|moment| at(moment).format("%Y-%m-%d %H:%M").to_string())
            .unwrap_or_default(),
        (_, Value::Object(values)) => {
            let name = values.get("text").or_else(|| values.get("name"));
            name.and_then(Value::as_str).unwrap_or_default().to_owned()
        }
        (_, Value::String(text)) => text.clone(),
        (_, other) => other.to_string(),
    };
    match told {
        Value::Array(values) if column.many => {
            let values = values.iter().map(one).filter(|words| !words.is_empty());
            values.collect::<Vec<_>>().join(", ")
        }
        _ => one(told),
    }
}

/// The file. It takes a while: not to be done where others wait.
pub fn file(name: &str, lines: &[Vec<Cell>]) -> Result<Vec<u8>> {
    written(name, lines).map_err(|error| Error::Internal(format!("no spreadsheet: {error}")))
}

fn written(name: &str, lines: &[Vec<Cell>]) -> std::result::Result<Vec<u8>, XlsxError> {
    let mut book = Workbook::new();
    let day = Format::new().set_num_format_index(DAY);
    let moment = Format::new().set_num_format_index(MOMENT);
    let title = Format::new().set_bold();
    let sheet = book.add_worksheet();
    sheet.set_name(sheet_name(name))?;
    sheet.set_freeze_panes(1, 0)?;
    for (row, cells) in (0..).zip(lines) {
        for (column, cell) in (0..).zip(cells) {
            write(
                sheet,
                (row, column),
                cell,
                (&day, &moment),
                (row == 0).then_some(&title),
            )?;
        }
    }
    sheet.autofit();
    book.save_to_buffer()
}

fn write(
    sheet: &mut Worksheet,
    (row, column): (u32, u16),
    cell: &Cell,
    (day, moment): (&Format, &Format),
    title: Option<&Format>,
) -> std::result::Result<(), XlsxError> {
    match (cell, title) {
        (Cell::Empty, _) => {}
        (Cell::Text(text), Some(title)) => {
            sheet.write_string_with_format(row, column, cut(text), title)?;
        }
        (Cell::Text(text), None) => {
            sheet.write_string(row, column, cut(text))?;
        }
        (Cell::Number(number), _) => {
            sheet.write_number(row, column, *number)?;
        }
        // No spreadsheet knows a day before 1900.
        (Cell::Day(at), _) => {
            if sheet.write_date_with_format(row, column, at, day).is_err() {
                sheet.write_string(row, column, at.to_string())?;
            }
        }
        (Cell::Moment(at), _) => {
            sheet.write_datetime_with_format(row, column, at, moment)?;
        }
    }
    Ok(())
}

fn cut(text: &str) -> String {
    // Counted as spreadsheets do.
    if text.encode_utf16().count() <= LONGEST_TEXT {
        return text.to_owned();
    }
    let mut left = LONGEST_TEXT - CUT.encode_utf16().count();
    let kept = text.chars().take_while(|one| {
        let size = one.len_utf16();
        let fits = size <= left;
        left = left.saturating_sub(size);
        fits
    });
    kept.collect::<String>() + CUT
}

fn sheet_name(name: &str) -> String {
    let name = name.replace(['[', ']', ':', '*', '?', '/', '\\'], " ");
    let name = name.trim_matches(|one: char| one == '\'' || one.is_whitespace());
    let mut left = LONGEST_NAME;
    let kept = name.chars().take_while(|one| {
        let fits = one.len_utf16() <= left;
        left = left.saturating_sub(one.len_utf16());
        fits
    });
    let kept: String = kept.collect();
    let kept = kept.trim_end_matches(['\'', ' ']);
    match kept.is_empty() {
        true => "CRM".to_owned(),
        false => kept.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn told(kind: Kind, many: bool, value: Value) -> Cell {
        let mut column = Column::new("one", YES, kind);
        column.many = many;
        cell(&column, &value, Language::Fr, &|at| at.naive_utc())
    }

    #[test]
    fn each_value_is_what_it_is() {
        let text = |text: &str| Cell::Text(text.to_owned());
        assert_eq!(told(Kind::Number, false, json!(12.5)), Cell::Number(12.5));
        assert_eq!(told(Kind::Text, false, json!("0612")), text("0612"));
        assert_eq!(told(Kind::Text, false, json!("=1+1")), text("=1+1"));
        assert_eq!(told(Kind::Text, false, Value::Null), Cell::Empty);
        assert_eq!(told(Kind::Boolean, false, json!(true)), text("Oui"));
        let day = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
        assert_eq!(told(Kind::Date, false, json!("2026-12-31")), Cell::Day(day));
        let moment = told(Kind::Moment, false, json!("2026-12-31T10:20:00Z"));
        assert_eq!(moment, Cell::Moment(day.and_hms_opt(10, 20, 0).unwrap()));
        let person = json!({ "key": "1", "name": null });
        assert_eq!(told(Kind::Person, false, person), Cell::Empty);
        assert_eq!(told(Kind::Number, true, json!([1, 2])), text("1, 2"));
        // Only the names of files: what they hold is never in the sheet.
        let files = json!([{ "key": "1", "state": "here", "name": "Contrat.pdf", "size": 12 },
                           { "key": "2", "state": "not_copied", "name": null },
                           { "key": "3", "state": "here", "name": "Plan.png", "size": 9 }]);
        let files = told(Kind::File, true, files);
        assert_eq!(files, text("Contrat.pdf, Plan.png"));
        let account = Column::new("account", YES, Kind::Record("account".to_owned()));
        let job = Column::new("job", YES, Kind::Text);
        let links = json!([{ "account": { "key": "1", "name": "Port" }, "job": "Gérante" },
                           { "account": { "key": "2", "name": "Quai" }, "job": null }]);
        let links = told(Kind::Group(vec![account, job]), true, links);
        assert_eq!(links, text("Port – Gérante, Quai"));
    }

    #[test]
    fn what_is_too_long_says_that_it_was_cut() {
        assert_eq!(cut("court"), "court");
        let long = cut(&"é".repeat(40_000));
        assert_eq!(long.encode_utf16().count(), LONGEST_TEXT);
        assert!(long.ends_with(CUT));
    }

    #[test]
    fn a_sheet_has_a_name_that_is_accepted() {
        assert_eq!(sheet_name("Comptes [2026/12]"), "Comptes  2026 12");
        assert_eq!(sheet_name("'?'"), "CRM");
        assert_eq!(sheet_name(&"a".repeat(50)).len(), 31);
        let lines = [vec![Cell::Text("Nom".to_owned())], vec![Cell::Empty]];
        assert!(file("Été : tous", &lines).unwrap().starts_with(b"PK"));
    }
}
