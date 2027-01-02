//! What a cell says, for a field of a given type.

use std::collections::{BTreeMap, HashMap};

use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::{Number, Value, json};
use ts_rs::TS;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::cell::Cell;
use crate::problem::Wrong;

/// How a file writes its dates or its numbers. Those that the spreadsheet knows as such need
/// none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ImportForm")]
pub enum Form {
    DayMonthYear,
    MonthDayYear,
    YearMonthDay,
    /// `1 234,56`
    Comma,
    /// `1,234.56`
    Point,
}

impl Form {
    /// The first one is the usual one.
    pub const DATES: [Self; 3] = [Self::DayMonthYear, Self::MonthDayYear, Self::YearMonthDay];
    pub const NUMBERS: [Self; 2] = [Self::Comma, Self::Point];
}

const YES: [&str; 9] = [
    "oui",
    "yes",
    "si",
    "ja",
    "vrai",
    "true",
    "verdadero",
    "wahr",
    "vero",
];
const NO: [&str; 8] = ["non", "no", "nein", "faux", "false", "falso", "falsch", "0"];

/// Two words that only their case, their accents or their spaces tell apart are the same.
pub fn plain(word: &str) -> String {
    let words: Vec<_> = word.split_whitespace().collect();
    let letters = words.join(" ").to_lowercase();
    letters
        .nfd()
        .filter(|one| !is_combining_mark(*one))
        .collect()
}

/// What goes from words to values: the keys are [`plain`].
#[derive(Debug, Default)]
pub struct Words {
    known: HashMap<String, String>,
    withdrawn: HashMap<String, String>,
}

impl Words {
    /// `values`: key of each value, its names, and whether it was withdrawn. `own`: what the
    /// import says of other words, that wins.
    pub fn of_list<'a>(
        values: impl Iterator<Item = (&'a str, Vec<&'a str>, bool)>,
        own: &BTreeMap<String, String>,
    ) -> Self {
        let mut words = Self::default();
        for (key, names, withdrawn) in values {
            let to = match withdrawn {
                true => &mut words.withdrawn,
                false => &mut words.known,
            };
            for name in names.into_iter().chain([key]) {
                to.entry(plain(name)).or_insert_with(|| key.to_owned());
            }
        }
        words.with(own)
    }

    pub fn yes_or_no(own: &BTreeMap<String, String>) -> Self {
        let mut words = Self::default();
        for (all, value) in [(&YES[..], "true"), (&["1"], "true"), (&NO[..], "false")] {
            let all = all
                .iter()
                .map(|word| ((*word).to_owned(), value.to_owned()));
            words.known.extend(all);
        }
        words.with(own)
    }

    fn with(mut self, own: &BTreeMap<String, String>) -> Self {
        let own = own.iter().map(|(word, value)| (plain(word), value.clone()));
        self.known.extend(own);
        self
    }

    pub fn find(&self, word: &str) -> Option<&str> {
        self.known.get(&plain(word)).map(String::as_str)
    }

    pub fn value(&self, cell: &Cell) -> Result<Value, Wrong> {
        let value = cell.told();
        match self.find(&value) {
            Some(key) => Ok(key.into()),
            None if self.withdrawn.contains_key(&plain(&value)) => {
                Err(Wrong::WithdrawnWord { value })
            }
            None => Err(Wrong::UnknownWord { value }),
        }
    }

    pub fn boolean(&self, cell: &Cell) -> Result<Value, Wrong> {
        if let Cell::Boolean(value) = cell {
            return Ok(json!(value));
        }
        let value = cell.told();
        match self.find(&value) {
            Some(found) => Ok(json!(found == "true")),
            None => Err(Wrong::NotYesOrNo { value }),
        }
    }
}

pub fn date(cell: &Cell, form: Form) -> Result<Value, Wrong> {
    let day = match cell {
        Cell::Day { day } => Some(*day),
        Cell::Moment { moment } => Some(moment.date()),
        Cell::Text(text) => read_date(text, form),
        _ => None,
    };
    let day = day.filter(|day| (1..=9999).contains(&day.year()));
    let day = day.ok_or_else(|| Wrong::NotADate { value: cell.told() })?;
    Ok(day.to_string().into())
}

/// Four digits for the year: nobody knows what `01/02/03` is. A time after it is left out.
fn read_date(text: &str, form: Form) -> Option<NaiveDate> {
    let mut parts = text.trim().splitn(2, [' ', 'T']);
    let day = parts.next()?;
    if parts.next().is_some_and(|time| !is_time(time)) {
        return None;
    }
    let parts: Vec<&str> = day.split(['/', '-', '.']).collect();
    let [one, two, three] = parts[..] else {
        return None;
    };
    let digits = |part: &str| part.bytes().all(|one| one.is_ascii_digit());
    let (year, month, day) = match form {
        // Everybody reads this one the same way.
        _ if one.len() == 4 => (one, two, three),
        Form::DayMonthYear => (three, two, one),
        Form::MonthDayYear => (three, one, two),
        _ => return None,
    };
    let sizes = year.len() == 4
        && [month, day]
            .iter()
            .all(|part| (1..=2).contains(&part.len()));
    if !sizes || ![year, month, day].into_iter().all(digits) {
        return None;
    }
    NaiveDate::from_ymd_opt(year.parse().ok()?, month.parse().ok()?, day.parse().ok()?)
}

fn is_time(text: &str) -> bool {
    text.contains(':')
        && text
            .chars()
            .all(|one| one.is_ascii_digit() || ":.+-Z ".contains(one))
}

pub fn number(cell: &Cell, form: Form) -> Result<Value, Wrong> {
    let number = match cell {
        Cell::Number(number) => whole_or_not(*number),
        Cell::Text(text) => read_number(text, form),
        _ => None,
    };
    let number = number.ok_or_else(|| Wrong::NotANumber { value: cell.told() })?;
    Ok(Value::Number(number))
}

fn whole_or_not(number: f64) -> Option<Number> {
    match number.fract() == 0.0 && number.abs() < 9e15 {
        true => Some(Number::from(number as i64)),
        false => Number::from_f64(number),
    }
}

/// What separates thousands has to be at its place: `12.5` is not `125`.
fn read_number(text: &str, form: Form) -> Option<Number> {
    let text = text.trim().trim_matches(['€', '$', '£']).trim();
    let (sign, digits) = match text.strip_prefix(['-', '−']) {
        Some(rest) => ("-", rest),
        None => ("", text.strip_prefix('+').unwrap_or(text)),
    };
    let (decimal, thousands) = match form {
        Form::Point => ('.', ','),
        _ => (',', '.'),
    };
    let (whole, decimals) = match digits.split_once(decimal) {
        Some((whole, decimals)) => (whole, Some(decimals)),
        None => (digits, None),
    };
    let separates =
        |one: char| one == thousands || one == '\'' || one == '’' || one.is_whitespace();
    let groups: Vec<&str> = whole.split(separates).collect();
    let is_digits = |part: &str| !part.is_empty() && part.bytes().all(|one| one.is_ascii_digit());
    let well_placed = groups.len() == 1
        || (groups[0].len() <= 3 && groups[1..].iter().all(|group| group.len() == 3));
    if !well_placed
        || !groups.iter().all(|group| is_digits(group))
        || decimals.is_some_and(|decimals| !is_digits(decimals))
    {
        return None;
    }
    let whole = groups.concat();
    match decimals {
        None => match format!("{sign}{whole}").parse::<i64>() {
            Ok(number) => Some(Number::from(number)),
            Err(_) => Number::from_f64(format!("{sign}{whole}").parse().ok()?),
        },
        Some(decimals) => whole_or_not(format!("{sign}{whole}.{decimals}").parse().ok()?),
    }
}

/// How these cells are written, among `forms`, when at least half of their texts are.
pub fn guess<'a>(forms: &[Form], cells: impl Iterator<Item = &'a Cell> + Clone) -> Option<Form> {
    let texts = cells.filter(|cell| matches!(cell, Cell::Text(_)));
    let all = texts.clone().count();
    let mut best = None;
    for form in forms {
        let read = texts
            .clone()
            .filter(|cell| match forms.contains(&Form::Comma) {
                true => number(cell, *form).is_ok(),
                false => date(cell, *form).is_ok(),
            });
        let read = read.count();
        if read * 2 >= all && read > best.map_or(0, |(_, most)| most) {
            best = Some((*form, read));
        }
    }
    best.map(|(form, _)| form)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> Cell {
        Cell::text(text)
    }

    #[test]
    fn a_date_is_read_in_the_form_of_the_file() {
        for (written, form, read) in [
            ("31/01/2026", Form::DayMonthYear, Some("2026-01-31")),
            ("1.2.2026", Form::DayMonthYear, Some("2026-02-01")),
            ("01-31-2026", Form::MonthDayYear, Some("2026-01-31")),
            ("2026-01-31", Form::DayMonthYear, Some("2026-01-31")),
            ("31/01/2026 08:30", Form::DayMonthYear, Some("2026-01-31")),
            (
                "2026-01-31T08:30:00Z",
                Form::YearMonthDay,
                Some("2026-01-31"),
            ),
            ("31/02/2026", Form::DayMonthYear, None),
            ("01/31/2026", Form::DayMonthYear, None),
            ("31/01/26", Form::DayMonthYear, None),
            ("31/01/2026", Form::YearMonthDay, None),
            ("31/01/2026 environ", Form::DayMonthYear, None),
            ("demain", Form::DayMonthYear, None),
        ] {
            let found = date(&text(written), form).ok();
            assert_eq!(found, read.map(Value::from), "{written}");
        }
        // A number that nobody formatted as a day is not one.
        assert!(date(&Cell::Number(46_053.0), Form::DayMonthYear).is_err());
        let day = NaiveDate::from_ymd_opt(2026, 1, 31).unwrap();
        let read = date(&Cell::Day { day }, Form::MonthDayYear).unwrap();
        assert_eq!(read, json!("2026-01-31"));
    }

    #[test]
    fn a_number_is_never_read_for_another() {
        for (written, form, read) in [
            ("12,5", Form::Comma, Some(json!(12.5))),
            ("1 234,50 €", Form::Comma, Some(json!(1234.5))),
            ("1\u{202f}234", Form::Comma, Some(json!(1234))),
            ("1.234.567,8", Form::Comma, Some(json!(1_234_567.8))),
            ("-3", Form::Comma, Some(json!(-3))),
            ("12.5", Form::Comma, None),
            ("12,5", Form::Point, None),
            ("1,234.5", Form::Point, Some(json!(1234.5))),
            ("12.0", Form::Point, Some(json!(12))),
            ("12 %", Form::Comma, None),
            (",5", Form::Comma, None),
            ("1e3", Form::Point, None),
            ("", Form::Comma, None),
        ] {
            assert_eq!(number(&text(written), form).ok(), read, "{written}");
        }
        assert_eq!(number(&Cell::Number(12.0), Form::Comma).unwrap(), json!(12));
        assert!(number(&Cell::Boolean(true), Form::Comma).is_err());
    }

    #[test]
    fn the_form_is_guessed_from_the_cells() {
        let dates = ["01/02/2026", "13/02/2026"].map(text);
        assert_eq!(guess(&Form::DATES, dates.iter()), Some(Form::DayMonthYear));
        let dates = ["01/02/2026", "02/13/2026"].map(text);
        assert_eq!(guess(&Form::DATES, dates.iter()), Some(Form::MonthDayYear));
        let numbers = ["12.5", "1"].map(text);
        assert_eq!(guess(&Form::NUMBERS, numbers.iter()), Some(Form::Point));
        let words = ["Chaise", "Table", "12"].map(text);
        assert_eq!(guess(&Form::NUMBERS, words.iter()), None);
    }

    #[test]
    fn words_go_to_the_values_of_a_list() {
        let own = BTreeMap::from([("Mobilier".to_owned(), "furniture".to_owned())]);
        let values = [
            ("furniture", vec!["Meubles", "Furniture"], false),
            ("lamps", vec!["Éclairage"], false),
            ("toys", vec!["Jouets"], true),
        ];
        let words = Words::of_list(values.into_iter(), &own);
        for (word, key) in [
            ("meubles", "furniture"),
            (" MOBILIER ", "furniture"),
            ("eclairage", "lamps"),
            ("lamps", "lamps"),
        ] {
            assert_eq!(words.value(&text(word)).unwrap(), json!(key));
        }
        let withdrawn = words.value(&text("Jouets"));
        assert!(matches!(withdrawn, Err(Wrong::WithdrawnWord { .. })));
        let unknown = words.value(&text("Jardin"));
        assert!(matches!(unknown, Err(Wrong::UnknownWord { .. })));

        let own = BTreeMap::from([("En vente".to_owned(), "true".to_owned())]);
        let words = Words::yes_or_no(&own);
        for (cell, value) in [
            (text("Oui"), true),
            (text("sí"), true),
            (text("en vente"), true),
            (Cell::Number(1.0), true),
            (Cell::Number(0.0), false),
            (Cell::Boolean(false), false),
            (text("FAUX"), false),
        ] {
            assert_eq!(words.boolean(&cell).unwrap(), json!(value));
        }
        assert!(words.boolean(&text("peut-être")).is_err());
    }
}
