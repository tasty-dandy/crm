//! Reads the file that someone sends. Whatever it has is hostile until it was counted: an
//! archive is opened with a limit on what comes out of it, and no formula ever runs.

use std::collections::HashSet;
use std::io::{Cursor, Read};

use calamine::{Data, DataRef, Reader, Xlsx, XlsxError};
use chrono::NaiveDateTime;
use crm_kernel::{Error, Result};
use encoding_rs::{Encoding, UTF_8, WINDOWS_1252};
use zip::ZipArchive;

use crate::cell::Cell;
use crate::reason::Reason;

const MEGABYTE: usize = 1 << 20;
pub const MAX_BYTES: usize = 50 * MEGABYTE;
pub const MAX_ROWS: usize = 100_000;
pub const MAX_COLUMNS: usize = 200;
/// What a spreadsheet allows in a cell.
pub const MAX_CELL: usize = 32_767;
/// Of what an archive has once it is open, and of all the texts of a sheet: a text that is
/// written once there can be in every cell.
const MAX_OPENED: u64 = 400 * MEGABYTE as u64;
const MAX_TEXTS: usize = 200 * MEGABYTE;
const MAX_ENTRIES: usize = 2_000;
const MAX_SHEETS: usize = 200;

/// How the files that only the old versions of Excel read start, and those that have a
/// password.
const OLD: &[u8] = &[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1];
const ARCHIVE: &[u8] = b"PK";
const SEPARATORS: [u8; 4] = *b";,\t|";

/// One sheet of a file, without its empty rows.
#[derive(Debug, PartialEq)]
pub struct Sheet {
    /// All those of the file, in order. None in a CSV.
    pub sheets: Vec<String>,
    pub name: Option<String>,
    /// Titles of the columns, each one different from the others.
    pub headers: Vec<String>,
    pub rows: Vec<Row>,
}

#[derive(Debug, PartialEq)]
pub struct Row {
    /// As the spreadsheet counts them, from 1.
    pub number: i32,
    /// As many as the headers.
    pub cells: Vec<Cell>,
}

fn refused<T>(reason: Reason) -> Result<T> {
    Err(Error::invalid(reason).on("file"))
}

fn unreadable<T>() -> Result<T> {
    refused(Reason::FileUnreadable)
}

/// `sheet`: the one to read, or the first one. It takes a while: not to be done where others
/// wait.
pub fn read(bytes: &[u8], sheet: Option<&str>) -> Result<Sheet> {
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return refused(Reason::FileEmpty);
    }
    if bytes.starts_with(OLD) {
        let mark: Vec<u8> = "EncryptedPackage"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        let protected = bytes.windows(mark.len()).any(|part| part == mark);
        return refused(match protected {
            true => Reason::FileProtected,
            false => Reason::FileUnreadable,
        });
    }
    match bytes.starts_with(ARCHIVE) {
        true => read_book(bytes, sheet),
        false => read_text(bytes),
    }
}

/// Opens all of it once, without keeping anything.
fn check_archive(bytes: &[u8]) -> Result<()> {
    let Ok(mut archive) = ZipArchive::new(Cursor::new(bytes)) else {
        return unreadable();
    };
    if archive.len() > MAX_ENTRIES {
        return refused(Reason::FileTooHeavy);
    }
    let mut left = MAX_OPENED;
    for rank in 0..archive.len() {
        let Ok(entry) = archive.by_index(rank) else {
            return unreadable();
        };
        // What the archive says of its size proves nothing.
        match std::io::copy(&mut entry.take(left + 1), &mut std::io::sink()) {
            Ok(size) if size > left => return refused(Reason::FileTooHeavy),
            Ok(size) => left -= size,
            Err(_) => return unreadable(),
        }
    }
    Ok(())
}

fn read_book(bytes: &[u8], sheet: Option<&str>) -> Result<Sheet> {
    check_archive(bytes)?;
    let mut book = match Xlsx::new(Cursor::new(bytes)) {
        Ok(book) => book,
        Err(XlsxError::Password) => return refused(Reason::FileProtected),
        Err(_) => return unreadable(),
    };
    let sheets = book.sheet_names();
    if sheets.len() > MAX_SHEETS {
        return refused(Reason::FileTooHeavy);
    }
    let name = match sheet {
        // The only one is the right one, as in the file of the refused rows.
        Some(asked) if sheets.len() > 1 => sheets.iter().find(|name| *name == asked),
        _ => sheets.first(),
    };
    let Some(name) = name.cloned() else {
        return match sheet.filter(|_| !sheets.is_empty()) {
            Some(asked) => refused(Reason::SheetMissing {
                name: asked.to_owned(),
                sheets,
            }),
            None => refused(Reason::FileEmpty),
        };
    };
    let Ok(mut cells) = book.worksheet_cells_reader(&name) else {
        return unreadable();
    };
    let mut table = Table::default();
    loop {
        let (row, column, value) = match cells.next_cell() {
            Ok(Some(cell)) => {
                let (row, column) = cell.get_position();
                (row, column, told(cell.get_value()))
            }
            Ok(None) => break,
            Err(_) => return unreadable(),
        };
        table.add(row, column as usize, value)?;
    }
    table.done(sheets, Some(name))
}

fn told(value: &DataRef<'_>) -> Cell {
    match Data::from(value.clone()) {
        Data::Empty => Cell::Empty,
        Data::Int(number) => Cell::Number(number as f64),
        Data::Float(number) => Cell::Number(number),
        Data::String(text) => Cell::text(text),
        Data::Bool(value) => Cell::Boolean(value),
        Data::DateTime(moment) if moment.is_datetime() => match moment.as_datetime() {
            Some(moment) => Cell::at(moment),
            None => Cell::Number(moment.as_f64()),
        },
        Data::DateTime(duration) => Cell::Number(duration.as_f64()),
        Data::DateTimeIso(text) | Data::DurationIso(text) => match text.parse::<NaiveDateTime>() {
            Ok(moment) => Cell::at(moment),
            Err(_) => match text.parse() {
                Ok(day) => Cell::Day { day },
                Err(_) => Cell::text(text),
            },
        },
        Data::Error(error) => Cell::Fault {
            fault: error.to_string(),
        },
    }
}

fn read_text(bytes: &[u8]) -> Result<Sheet> {
    // No text has one, whatever its encoding here.
    let text = match Encoding::for_bom(bytes) {
        Some((encoding, size)) => encoding.decode_without_bom_handling(&bytes[size..]).0,
        None if bytes.contains(&0) => return unreadable(),
        None => match UTF_8.decode_without_bom_handling_and_without_replacement(bytes) {
            Some(text) => text,
            None => WINDOWS_1252.decode_without_bom_handling(bytes).0,
        },
    };
    let mut text = text.as_ref();
    // Written by Excel for itself.
    let mut row = 0;
    let mut separator = None;
    let first = text.lines().next().unwrap_or_default();
    if let Some(told) = first.strip_prefix("sep=")
        && told.len() == 1
    {
        separator = told.bytes().next();
        text = &text[first.len()..];
        text = text.strip_prefix('\r').unwrap_or(text);
        text = text.strip_prefix('\n').unwrap_or(text);
        row = 1;
    }
    let separator = separator.unwrap_or_else(|| separator_of(text));
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(separator)
        .from_reader(text.as_bytes());
    let mut table = Table::default();
    for record in reader.records() {
        let Ok(record) = record else {
            return unreadable();
        };
        let start = record.position().map_or(0, csv::Position::byte) as usize;
        row += skipped_lines(text, start);
        for (column, value) in record.iter().enumerate() {
            table.add(row, column, Cell::text(value))?;
        }
        // A cell on several lines is a single row for a spreadsheet.
        row += 1;
    }
    table.done(Vec::new(), None)
}

/// Empty lines there, that the reader goes past without telling.
fn skipped_lines(text: &str, start: usize) -> u32 {
    let (before, after) = (&text.as_bytes()[..start], &text.as_bytes()[start..]);
    // The end of the line before can be in two parts.
    let half = before.ends_with(b"\r") && after.starts_with(b"\n");
    let empty = after.iter().take_while(|one| b"\r\n".contains(one));
    empty.filter(|one| **one == b'\n').count() as u32 - u32::from(half)
}

/// The one that cuts the first lines in the most columns, the same number each time.
fn separator_of(text: &str) -> u8 {
    let score = |separator: u8| {
        let mut reader = csv::ReaderBuilder::new()
            .has_headers(false)
            .flexible(true)
            .delimiter(separator)
            .from_reader(text.as_bytes());
        let sizes = reader.records().take(20).map_while(|one| one.ok());
        let sizes: Vec<usize> = sizes.map(|record| record.len()).collect();
        let first = sizes.first().copied().unwrap_or(1);
        let same = sizes.iter().filter(|size| **size == first).count();
        match first {
            0 | 1 => (0, 0),
            _ => (same * 100 / sizes.len().max(1), first),
        }
    };
    let mut best = (SEPARATORS[0], (0, 0));
    for separator in SEPARATORS {
        let found = score(separator);
        if found > best.1 {
            best = (separator, found);
        }
    }
    best.0
}

/// What is read so far, within its limits.
#[derive(Default)]
struct Table {
    rows: Vec<(u32, Vec<Cell>)>,
    weight: usize,
}

impl Table {
    fn add(&mut self, row: u32, column: usize, cell: Cell) -> Result<()> {
        if cell.is_empty() {
            return Ok(());
        }
        if column >= MAX_COLUMNS {
            return refused(Reason::TooManyColumns { max: MAX_COLUMNS });
        }
        if let Cell::Text(text) = &cell
            && text.len() > MAX_CELL
            && text.chars().count() > MAX_CELL
        {
            return refused(Reason::CellTooLong {
                row: row.saturating_add(1),
                max: MAX_CELL,
            });
        }
        self.weight += cell.weight();
        if self.weight > MAX_TEXTS {
            return refused(Reason::FileTooHeavy);
        }
        if self.rows.last().is_none_or(|(last, _)| *last != row) {
            // With the one of the titles.
            if self.rows.len() > MAX_ROWS {
                return refused(Reason::TooManyRows { max: MAX_ROWS });
            }
            if row >= i32::MAX as u32 || self.rows.last().is_some_and(|(last, _)| *last > row) {
                return unreadable();
            }
            self.rows.push((row, Vec::new()));
        }
        let cells = &mut self.rows.last_mut().expect("just added").1;
        if cells.len() <= column {
            cells.resize(column + 1, Cell::Empty);
        }
        cells[column] = cell;
        Ok(())
    }

    fn done(self, sheets: Vec<String>, name: Option<String>) -> Result<Sheet> {
        let mut rows = self.rows.into_iter();
        let Some((_, titles)) = rows.next() else {
            return refused(Reason::FileEmpty);
        };
        let rows: Vec<(u32, Vec<Cell>)> = rows.collect();
        if rows.is_empty() {
            return refused(Reason::FileEmpty);
        }
        let width = rows.iter().map(|(_, cells)| cells.len());
        let width = width.max().unwrap_or(0).max(titles.len());
        let headers = headers(&titles, width);
        let rows = rows.into_iter().map(|(row, mut cells)| {
            cells.resize(width, Cell::Empty);
            Row {
                number: row as i32 + 1,
                cells,
            }
        });
        Ok(Sheet {
            sheets,
            name,
            headers,
            rows: rows.collect(),
        })
    }
}

/// A column without a title has its letter, and one that is there again its rank.
fn headers(titles: &[Cell], width: usize) -> Vec<String> {
    let mut taken = HashSet::new();
    let titles = (0..width).map(|column| {
        let title = titles.get(column).map(Cell::told).unwrap_or_default();
        let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
        let title = match title.is_empty() {
            true => letters(column),
            false => title,
        };
        let mut name = title.clone();
        let mut rank = 2;
        while !taken.insert(same(&name)) {
            name = format!("{title} ({rank})");
            rank += 1;
        }
        name
    });
    titles.collect()
}

/// As spreadsheets name their columns.
fn letters(mut column: usize) -> String {
    let mut name = Vec::new();
    loop {
        name.insert(0, b'A' + (column % 26) as u8);
        if column < 26 {
            break;
        }
        column = column / 26 - 1;
    }
    String::from_utf8_lossy(&name).into_owned()
}

/// Two titles that only their case or their spaces tell apart are the same.
pub fn same(title: &str) -> String {
    let words: Vec<_> = title.split_whitespace().collect();
    words.join(" ").to_lowercase()
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use chrono::NaiveDate;
    use rust_xlsxwriter::{Format, Formula, Workbook};
    use serde_json::{Value, json};
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    use super::*;

    fn why(bytes: &[u8]) -> Value {
        let error = read(bytes, None).unwrap_err();
        assert_eq!(error.field(), Some("file"));
        Value::Object(error.told())
    }

    fn texts(sheet: &Sheet) -> Vec<(i32, Vec<String>)> {
        let rows = sheet.rows.iter();
        rows.map(|row| (row.number, row.cells.iter().map(Cell::told).collect()))
            .collect()
    }

    fn book(fill: impl FnOnce(&mut Workbook)) -> Vec<u8> {
        let mut book = Workbook::new();
        fill(&mut book);
        book.save_to_buffer().unwrap()
    }

    #[test]
    fn a_text_is_read_whatever_wrote_it() {
        let expected = [(2, vec!["Chaise à bras".to_owned(), "12,5".to_owned()])];
        let windows = WINDOWS_1252
            .encode("Libellé;Prix\r\nChaise à bras;12,5\r\n")
            .0;
        for bytes in [
            "Libellé;Prix\nChaise à bras;12,5".as_bytes(),
            "\u{feff}Libellé;Prix\r\nChaise à bras;12,5\r\n".as_bytes(),
            "Libellé,Prix\nChaise à bras,\"12,5\"\n".as_bytes(),
            "Libellé\tPrix\nChaise à bras\t12,5\n".as_bytes(),
            &windows,
        ] {
            let sheet = read(bytes, None).unwrap();
            assert_eq!(sheet.headers, ["Libellé", "Prix"]);
            assert_eq!(texts(&sheet), expected);
        }
        let told = read(b"sep=,\nA,B;C\n1,2;3\n", None).unwrap();
        assert_eq!(told.headers, ["A", "B;C"]);
        assert_eq!(told.rows[0].number, 3);
    }

    #[test]
    fn rows_are_counted_as_the_spreadsheet_does() {
        let sheet = read(b"A;B\n\n\"on two\nlines\";1\n;;\nnext;2;3\n", None).unwrap();
        let numbers: Vec<_> = sheet.rows.iter().map(|row| row.number).collect();
        assert_eq!(numbers, [3, 5]);
        // One cell more than titles.
        assert_eq!(sheet.headers, ["A", "B", "C"]);
        assert_eq!(sheet.rows[0].cells.len(), 3);
    }

    #[test]
    fn titles_are_told_apart() {
        let sheet = read(b" Nom ;;nom;Nom\nx;y;z;t", None).unwrap();
        assert_eq!(sheet.headers, ["Nom", "B", "nom (2)", "Nom (3)"]);
        assert_eq!(letters(25), "Z");
        assert_eq!(letters(26), "AA");
        assert_eq!(same("  Date  DE vente"), "date de vente");
    }

    #[test]
    fn a_book_keeps_the_type_of_its_cells() {
        let day = NaiveDate::from_ymd_opt(2026, 1, 31).unwrap();
        let bytes = book(|book| {
            let format = Format::new().set_num_format("dd/mm/yyyy");
            let sheet = book.add_worksheet().set_name("Notes").unwrap();
            sheet.write_string(0, 0, "Rien").unwrap();
            let sheet = book.add_worksheet().set_name("Produits").unwrap();
            for (column, title) in ["Nom", "Date", "Prix", "Actif", "Total"].iter().enumerate() {
                sheet.write_string(0, column as u16, *title).unwrap();
            }
            sheet.write_string(2, 0, "Chaise").unwrap();
            sheet.write_date_with_format(2, 1, day, &format).unwrap();
            sheet.write_number(2, 2, 12.5).unwrap();
            sheet.write_boolean(2, 3, true).unwrap();
            // Its last value is read, and it never runs.
            let formula = Formula::new("=C3*2").set_result("25");
            sheet.write_formula(2, 4, formula).unwrap();
        });
        let sheet = read(&bytes, Some("Produits")).unwrap();
        assert_eq!(sheet.sheets, ["Notes", "Produits"]);
        assert_eq!(
            sheet.rows,
            [Row {
                number: 3,
                cells: vec![
                    Cell::text("Chaise"),
                    Cell::Day { day },
                    Cell::Number(12.5),
                    Cell::Boolean(true),
                    Cell::Number(25.0),
                ],
            }]
        );
        let gone = read(&bytes, Some("Autre")).unwrap_err();
        assert_eq!(
            Value::Object(gone.told()),
            json!({ "reason": "sheet_missing", "name": "Autre", "sheets": ["Notes", "Produits"] })
        );
        // The first one only has titles.
        assert_eq!(why(&bytes), json!({ "reason": "file_empty" }));
    }

    #[test]
    fn what_cannot_be_read_says_why() {
        assert_eq!(why(b""), json!({ "reason": "file_empty" }));
        assert_eq!(why(b" \r\n"), json!({ "reason": "file_empty" }));
        assert_eq!(why(b"Nom;Prix\n"), json!({ "reason": "file_empty" }));
        assert_eq!(why(b"%PDF\0\x01"), json!({ "reason": "file_unreadable" }));
        assert_eq!(
            why(b"PK\x03\x04 broken"),
            json!({ "reason": "file_unreadable" })
        );
        assert_eq!(why(OLD), json!({ "reason": "file_unreadable" }));
        let mut protected = OLD.to_vec();
        protected.extend("EncryptedPackage".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(why(&protected), json!({ "reason": "file_protected" }));
        let mut other = ZipWriter::new(Cursor::new(Vec::new()));
        other
            .start_file("photo.txt", SimpleFileOptions::default())
            .unwrap();
        let other = other.finish().unwrap().into_inner();
        assert_eq!(why(&other), json!({ "reason": "file_unreadable" }));
    }

    #[test]
    fn limits_are_checked_while_it_is_read() {
        let mut bomb = ZipWriter::new(Cursor::new(Vec::new()));
        bomb.start_file("xl/workbook.xml", SimpleFileOptions::default())
            .unwrap();
        let zeros = vec![0; MEGABYTE];
        for _ in 0..=MAX_OPENED / MEGABYTE as u64 {
            bomb.write_all(&zeros).unwrap();
        }
        let bomb = bomb.finish().unwrap().into_inner();
        assert!(bomb.len() < MEGABYTE);
        assert_eq!(why(&bomb), json!({ "reason": "file_too_heavy" }));

        let wide = "x;".repeat(MAX_COLUMNS + 1) + "\n1";
        assert_eq!(
            why(wide.as_bytes()),
            json!({ "reason": "too_many_columns", "max": MAX_COLUMNS })
        );
        let long = format!("A;B\n1;{}", "é".repeat(MAX_CELL + 1));
        assert_eq!(
            why(long.as_bytes()),
            json!({ "reason": "cell_too_long", "row": 2, "max": MAX_CELL })
        );
        let rows = "A;B\n".to_owned() + &"1;2\n".repeat(MAX_ROWS);
        assert_eq!(read(rows.as_bytes(), None).unwrap().rows.len(), MAX_ROWS);
        let rows = rows + "1;2\n";
        assert_eq!(
            why(rows.as_bytes()),
            json!({ "reason": "too_many_rows", "max": MAX_ROWS })
        );
    }
}
