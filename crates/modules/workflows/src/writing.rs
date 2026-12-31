//! How a value is written in a text: in the language of the company, with the customs of
//! its country. Nothing here reads the database.

use chrono::{Datelike, NaiveDate};
use crm_kernel::culture::{Culture, Language, Names};
use crm_presets::Look;
use serde_json::Value;

const YES: Names = Names::new("Oui", "Yes", "Sí", "Ja", "Sì");
const NO: Names = Names::new("Non", "No", "No", "Nein", "No");

/// Between thousands.
const NARROW: &str = "\u{202f}";
const WIDE: &str = "\u{a0}";

#[rustfmt::skip]
fn months(language: Language) -> [&'static str; 12] {
    match language {
        Language::Fr => ["janvier", "février", "mars", "avril", "mai", "juin", "juillet",
            "août", "septembre", "octobre", "novembre", "décembre"],
        Language::En => ["January", "February", "March", "April", "May", "June", "July",
            "August", "September", "October", "November", "December"],
        Language::Es => ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio",
            "agosto", "septiembre", "octubre", "noviembre", "diciembre"],
        Language::De => ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli",
            "August", "September", "Oktober", "November", "Dezember"],
        Language::It => ["gennaio", "febbraio", "marzo", "aprile", "maggio", "giugno", "luglio",
            "agosto", "settembre", "ottobre", "novembre", "dicembre"],
    }
}

pub fn yes_or_no(value: bool, culture: Culture) -> &'static str {
    let names = if value { YES } else { NO };
    names.get(culture.language())
}

/// « 31/12/2026 », or « 31 décembre 2026 ».
pub fn date(day: NaiveDate, look: Look, culture: Culture) -> String {
    let (y, m, d) = (day.year(), day.month(), day.day());
    if look != Look::LongDate {
        return match culture {
            Culture::EnUs => format!("{m:02}/{d:02}/{y:04}"),
            Culture::FrCa => format!("{y:04}-{m:02}-{d:02}"),
            Culture::FrCh | Culture::DeDe | Culture::DeAt | Culture::DeCh | Culture::ItCh => {
                format!("{d:02}.{m:02}.{y:04}")
            }
            _ => format!("{d:02}/{m:02}/{y:04}"),
        };
    }
    let month = months(culture.language())[day.month0() as usize];
    match culture {
        Culture::EnUs => return format!("{month} {d}, {y}"),
        _ if culture.language() == Language::Fr && d == 1 => return format!("1er {month} {y}"),
        _ => {}
    }
    match culture.language() {
        Language::Es => format!("{d} de {month} de {y}"),
        Language::De => format!("{d}. {month} {y}"),
        _ => format!("{d} {month} {y}"),
    }
}

/// « 1250,5 », or « 1 250,50 » for an amount. A number can be a reference: only an amount
/// has its thousands apart.
pub fn number(value: &Value, look: Look, culture: Culture) -> String {
    let (point, thousands) = match culture {
        Culture::FrFr | Culture::FrBe => (",", NARROW),
        Culture::FrCa | Culture::DeAt => (",", WIDE),
        Culture::FrCh => (",", "'"),
        Culture::DeCh | Culture::ItCh => (".", "'"),
        Culture::EnGb | Culture::EnUs | Culture::EsMx => (".", ","),
        Culture::EsEs | Culture::DeDe | Culture::ItIt => (",", "."),
    };
    let plain = value.to_string();
    let amount = (look == Look::Amount).then(|| value.as_f64()).flatten();
    let Some(amount) = amount else {
        return plain.replace('.', point);
    };
    let text = format!("{amount:.2}");
    let (sign, text) = match text.strip_prefix('-') {
        Some("0.00") => ("", "0.00"),
        Some(rest) => ("-", rest),
        None => ("", text.as_str()),
    };
    let (whole, cents) = text.split_once('.').unwrap_or((text, "00"));
    let mut grouped = String::new();
    for (place, digit) in whole.chars().enumerate() {
        if place > 0 && (whole.len() - place).is_multiple_of(3) {
            grouped.push_str(thousands);
        }
        grouped.push(digit);
    }
    format!("{sign}{grouped}{point}{cents}")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn dates_follow_the_customs_of_the_country() {
        let day = NaiveDate::from_ymd_opt(2026, 3, 1).unwrap();
        // As the browsers write them, but for the first day in French.
        for (culture, short, long) in [
            (Culture::FrFr, "01/03/2026", "1er mars 2026"),
            (Culture::FrBe, "01/03/2026", "1er mars 2026"),
            (Culture::FrCh, "01.03.2026", "1er mars 2026"),
            (Culture::FrCa, "2026-03-01", "1er mars 2026"),
            (Culture::EnGb, "01/03/2026", "1 March 2026"),
            (Culture::EnUs, "03/01/2026", "March 1, 2026"),
            (Culture::EsEs, "01/03/2026", "1 de marzo de 2026"),
            (Culture::EsMx, "01/03/2026", "1 de marzo de 2026"),
            (Culture::DeDe, "01.03.2026", "1. März 2026"),
            (Culture::DeAt, "01.03.2026", "1. März 2026"),
            (Culture::DeCh, "01.03.2026", "1. März 2026"),
            (Culture::ItIt, "01/03/2026", "1 marzo 2026"),
            (Culture::ItCh, "01.03.2026", "1 marzo 2026"),
        ] {
            assert_eq!(date(day, Look::ShortDate, culture), short);
            assert_eq!(date(day, Look::AsIs, culture), short);
            assert_eq!(date(day, Look::LongDate, culture), long);
        }
        let last = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
        let long = date(last, Look::LongDate, Culture::FrFr);
        assert_eq!(long, "31 décembre 2026");
    }

    #[test]
    fn numbers_too() {
        let amount = |value: Value, culture| number(&value, Look::Amount, culture);
        for (culture, plain, expected) in [
            (Culture::FrFr, "12345,6", "12\u{202f}345,60"),
            (Culture::FrBe, "12345,6", "12\u{202f}345,60"),
            (Culture::FrCh, "12345,6", "12'345,60"),
            (Culture::FrCa, "12345,6", "12\u{a0}345,60"),
            (Culture::EnGb, "12345.6", "12,345.60"),
            (Culture::EnUs, "12345.6", "12,345.60"),
            (Culture::EsEs, "12345,6", "12.345,60"),
            (Culture::EsMx, "12345.6", "12,345.60"),
            (Culture::DeDe, "12345,6", "12.345,60"),
            (Culture::DeAt, "12345,6", "12\u{a0}345,60"),
            (Culture::DeCh, "12345.6", "12'345.60"),
            (Culture::ItIt, "12345,6", "12.345,60"),
            (Culture::ItCh, "12345.6", "12'345.60"),
        ] {
            assert_eq!(number(&json!(12345.6), Look::AsIs, culture), plain);
            assert_eq!(amount(json!(12345.6), culture), expected);
        }
        // A reference stays one.
        assert_eq!(number(&json!(1042), Look::AsIs, Culture::FrFr), "1042");
        for (value, expected) in [
            (json!(0), "0.00"),
            (json!(-0.001), "0.00"),
            (json!(-999), "-999.00"),
            (json!(-1_234_567.891), "-1,234,567.89"),
        ] {
            assert_eq!(amount(value, Culture::EnGb), expected);
        }
    }

    #[test]
    fn yes_and_no_are_words() {
        assert_eq!(yes_or_no(true, Culture::FrFr), "Oui");
        assert_eq!(yes_or_no(false, Culture::DeAt), "Nein");
    }
}
