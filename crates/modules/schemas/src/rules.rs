//! What a value has to respect: the norm of a text, or the limits of a number
//! or of a date. The forms, the tries and the counts all come here.
//!
//! Tenants write regular expressions and share the server. The engine never goes
//! back, so its time only grows with the size of the expression and that of the
//! value: both are limited, and so is the time given to a whole request.

use std::borrow::Cow;
use std::sync::{LazyLock, OnceLock};
use std::time::{Duration, Instant};

use chrono::{Datelike, NaiveDate, TimeDelta, Utc};
use crm_kernel::Error;
use crm_kernel::culture::Labels;
use crm_kernel::text::normalized_email;
use regex::{Regex, RegexBuilder};
use regex_syntax::ast::ErrorKind;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;
use uuid::Uuid;

use crate::Reason;
use crate::model::{Field, FieldType};

/// A longer text respects no norm.
const MAX_LENGTH: usize = 1_000;
/// Of an expression once compiled, in bytes.
const MAX_SIZE: usize = 3 << 20;
/// Of the groups inside others, in an expression.
const MAX_DEPTH: u32 = 50;

/// How a text is to be written. Several properties can have the same.
#[derive(Debug, Serialize, Deserialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Norm {
    pub id: Uuid,
    /// Never changes.
    pub key: String,
    /// The one that brings it. None for those of the tenant, who can only
    /// change these.
    pub module: Option<String>,
    #[sqlx(json)]
    pub labels: Labels,
    /// A regular expression for the whole value. None for what the CRM checks
    /// itself.
    pub pattern: Option<String>,
    /// A value that respects it.
    pub example: String,
    /// Shown when a value is refused.
    #[sqlx(json)]
    pub messages: Labels,
    #[serde(skip)]
    #[sqlx(skip)]
    #[ts(skip)]
    compiled: OnceLock<Option<Regex>>,
}

impl Norm {
    /// The value as it is to be kept. `None` if it does not respect the norm.
    pub fn check<'a>(&self, text: &'a str) -> Option<Cow<'a, str>> {
        let text = text.trim();
        if text.chars().nth(MAX_LENGTH).is_some() {
            return None;
        }
        let Some(pattern) = &self.pattern else {
            return native(&self.key, text);
        };
        let compiled = self.compiled.get_or_init(|| compile(pattern).ok());
        let accepted = compiled.as_ref().is_some_and(|regex| regex.is_match(text));
        accepted.then_some(Cow::Borrowed(text))
    }

    /// The same one, with another expression.
    pub fn with_pattern(&self, pattern: &str) -> Self {
        Self {
            id: self.id,
            key: self.key.clone(),
            module: self.module.clone(),
            labels: self.labels.clone(),
            pattern: Some(pattern.to_owned()),
            example: self.example.clone(),
            messages: self.messages.clone(),
            compiled: OnceLock::new(),
        }
    }

    /// Compiles it now: this takes much longer than a check, and is not a part
    /// of its time.
    fn prepare(&self) {
        if let Some(pattern) = &self.pattern {
            self.compiled.get_or_init(|| compile(pattern).ok());
        }
    }

    /// Why a value is refused, in the words of whoever wrote the norm.
    pub fn refusal(&self) -> Reason {
        Reason::OffNorm {
            messages: self.messages.clone(),
            example: self.example.clone(),
        }
    }
}

/// Whether a value respects an expression that is not saved yet.
pub fn accepts(pattern: &str, value: &str) -> Result<bool, Reason> {
    let regex = compile(pattern)?;
    let value = value.trim();
    Ok(value.chars().nth(MAX_LENGTH).is_none() && regex.is_match(value))
}

/// What is wrong in a regular expression.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PatternProblem {
    /// `[` without `]`.
    ClassUnclosed,
    /// `(` without `)`.
    GroupUnclosed,
    /// `)` without `(`.
    GroupUnopened,
    /// `{` without `}`, or something else than numbers inside.
    Repetition,
    /// `*`, `+`, `?` or `{` after nothing.
    NothingToRepeat,
    /// The first one comes after the last one, as in `[z-a]`.
    Range,
    /// A `\` before something that means nothing.
    Escape,
    /// `(?=`, `(?!`, `(?<=`, `(?<!` or `\1`: the engine would have to go back.
    Unsupported,
    Other,
}

fn problem(error: &regex_syntax::Error) -> PatternProblem {
    let regex_syntax::Error::Parse(error) = error else {
        // Of a character class, e.g. `\p{Klingon}`.
        return PatternProblem::Escape;
    };
    match error.kind() {
        ErrorKind::ClassUnclosed => PatternProblem::ClassUnclosed,
        ErrorKind::GroupUnclosed => PatternProblem::GroupUnclosed,
        ErrorKind::GroupUnopened => PatternProblem::GroupUnopened,
        ErrorKind::RepetitionCountInvalid
        | ErrorKind::RepetitionCountDecimalEmpty
        | ErrorKind::RepetitionCountUnclosed
        | ErrorKind::DecimalEmpty
        | ErrorKind::DecimalInvalid => PatternProblem::Repetition,
        ErrorKind::RepetitionMissing => PatternProblem::NothingToRepeat,
        ErrorKind::ClassRangeInvalid | ErrorKind::ClassRangeLiteral => PatternProblem::Range,
        ErrorKind::ClassEscapeInvalid
        | ErrorKind::EscapeHexEmpty
        | ErrorKind::EscapeHexInvalid
        | ErrorKind::EscapeHexInvalidDigit
        | ErrorKind::EscapeUnexpectedEof
        | ErrorKind::EscapeUnrecognized
        | ErrorKind::UnicodeClassInvalid => PatternProblem::Escape,
        ErrorKind::UnsupportedBackreference | ErrorKind::UnsupportedLookAround => {
            PatternProblem::Unsupported
        }
        _ => PatternProblem::Other,
    }
}

/// An expression that the whole value has to match.
fn compile(pattern: &str) -> Result<Regex, Reason> {
    let wrong = |problem| Reason::PatternSyntax { problem };
    // By itself first: `a)|(b` would be right between parentheses.
    regex_syntax::ParserBuilder::new()
        .nest_limit(MAX_DEPTH)
        .build()
        .parse(pattern)
        .map_err(|error| wrong(problem(&error)))?;
    RegexBuilder::new(&format!(r"\A(?:{pattern})\z"))
        .size_limit(MAX_SIZE)
        .dfa_size_limit(MAX_SIZE)
        .build()
        .map_err(|error| match error {
            regex::Error::CompiledTooBig(_) => Reason::PatternTooBig,
            _ => wrong(PatternProblem::Other),
        })
}

/// The norms that an expression cannot tell, or not well.
fn native<'a>(key: &str, text: &'a str) -> Option<Cow<'a, str>> {
    // Written in groups to be read.
    let joined = || -> String { text.split_whitespace().collect() };
    match key {
        "schemas.email" => {
            let email = normalized_email(text).ok()?;
            let (_, host) = email.split_once('@')?;
            HOST.is_match(host).then(|| Cow::Owned(email.clone()))
        }
        "schemas.website" => WEBSITE.is_match(text).then_some(Cow::Borrowed(text)),
        "schemas.siren" => Some(joined()).filter(|n| is_siren(n)).map(Cow::Owned),
        "schemas.siret" => Some(joined()).filter(|n| is_siret(n)).map(Cow::Owned),
        "schemas.iban" => {
            let iban = joined().to_ascii_uppercase();
            is_iban(&iban).then_some(Cow::Owned(iban))
        }
        "schemas.vat_number" => {
            let number = joined().to_ascii_uppercase();
            VAT_NUMBER.is_match(&number).then_some(Cow::Owned(number))
        }
        _ => None,
    }
}

/// A name with a dot, in any alphabet.
const NAME: &str = r"([\p{L}\p{N}]([\p{L}\p{N}-]*[\p{L}\p{N}])?\.)+[\p{L}\p{N}-]{2,}";
static HOST: LazyLock<Regex> = LazyLock::new(|| fixed(NAME));
static WEBSITE: LazyLock<Regex> = LazyLock::new(|| {
    fixed(&format!(
        r"(?i)(https?://)?{NAME}(:[0-9]{{1,5}})?([/?#]\S*)?"
    ))
});

/// Of the member states, and of Northern Ireland. Greece is not GR here.
static VAT_NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    fixed(
        r"(?x)
        ATU[0-9]{8} | BE[01][0-9]{9} | BG[0-9]{9,10} | CY[0-9]{8}[A-Z] | CZ[0-9]{8,10} |
        DE[0-9]{9} | DK[0-9]{8} | EE[0-9]{9} | EL[0-9]{9} | ES[A-Z0-9][0-9]{7}[A-Z0-9] |
        FI[0-9]{8} | FR[A-HJ-NP-Z0-9]{2}[0-9]{9} | HR[0-9]{11} | HU[0-9]{8} |
        IE([0-9]{7}[A-W][A-IW]? | [0-9][A-Z+*][0-9]{5}[A-W]) | IT[0-9]{11} |
        LT([0-9]{9} | [0-9]{12}) | LU[0-9]{8} | LV[0-9]{11} | MT[0-9]{8} |
        NL[0-9]{9}B[0-9]{2} | PL[0-9]{10} | PT[0-9]{9} | RO[0-9]{2,10} | SE[0-9]{12} |
        SI[0-9]{8} | SK[0-9]{10} | XI([0-9]{9} | [0-9]{12} | (GD|HA)[0-9]{3})",
    )
});

pub(crate) fn fixed(pattern: &str) -> Regex {
    compile(pattern).expect("a right expression")
}

pub(crate) fn digits(text: &str, count: usize) -> Option<Vec<u32>> {
    let digits: Option<Vec<_>> = text.chars().map(|c| c.to_digit(10)).collect();
    digits.filter(|digits| digits.len() == count)
}

/// The algorithm of Luhn: every other digit is doubled, from the last one.
pub(crate) fn is_checked(digits: &[u32]) -> bool {
    let doubled = digits.iter().rev().enumerate().map(|(i, digit)| {
        let n = if i % 2 == 1 { digit * 2 } else { *digit };
        n / 10 + n % 10
    });
    doubled.sum::<u32>() % 10 == 0
}

pub(crate) fn is_siren(text: &str) -> bool {
    digits(text, 9).is_some_and(|digits| is_checked(&digits))
}

fn is_siret(text: &str) -> bool {
    digits(text, 14).is_some_and(|digits| {
        // La Poste has too many establishments for the usual check.
        let post = text.starts_with("356000000") && digits.iter().sum::<u32>() % 5 == 0;
        is_checked(&digits[..9]) && (is_checked(&digits) || post)
    })
}

/// Its country, then two check digits: with these four at the end and letters
/// as numbers from 10, the rest of a division by 97 is 1.
fn is_iban(text: &str) -> bool {
    let form = text.bytes().enumerate().all(|(i, byte)| match i {
        0 | 1 => byte.is_ascii_uppercase(),
        2 | 3 => byte.is_ascii_digit(),
        _ => byte.is_ascii_uppercase() || byte.is_ascii_digit(),
    });
    if !form || !(15..=34).contains(&text.len()) {
        return false;
    }
    let (start, rest) = text.split_at(4);
    let numbers = rest
        .chars()
        .chain(start.chars())
        .filter_map(|c| c.to_digit(36));
    let left = numbers.fold(0, |left, n| (left * if n > 9 { 100 } else { 10 } + n) % 97);
    left == 1
}

/// The day when a value is typed, as a limit.
const TODAY: &str = "today";

/// A date of the calendar, as the records have it.
pub fn date(value: &Value) -> Option<NaiveDate> {
    let date: NaiveDate = value.as_str()?.parse().ok()?;
    (1..=9999).contains(&date.year()).then_some(date)
}

/// Checks that the limits of a property are of its type.
pub fn clean_limits(
    field_type: FieldType,
    minimum: &mut Option<Value>,
    maximum: &mut Option<Value>,
) -> crm_kernel::Result<()> {
    for (name, limit) in [("minimum", minimum), ("maximum", maximum)] {
        let Some(value) = limit else { continue };
        let reason = match field_type {
            FieldType::Number if value.is_number() => continue,
            FieldType::Number => Reason::NumberExpected,
            FieldType::Date if value == TODAY => continue,
            FieldType::Date => match date(value) {
                Some(date) => {
                    *limit = Some(date.to_string().into());
                    continue;
                }
                None => Reason::DateExpected,
            },
            _ => Reason::RuleMismatch,
        };
        return Err(Error::invalid(reason).on(name));
    }
    Ok(())
}

/// Refuses limits that no value can respect.
pub fn check_order(minimum: &Option<Value>, maximum: &Option<Value>) -> crm_kernel::Result<()> {
    let (Some(min), Some(max)) = (minimum, maximum) else {
        return Ok(());
    };
    let reversed = match (min.as_f64(), max.as_f64()) {
        (Some(min), Some(max)) => min > max,
        // What starts later will have values one day. What is over never will.
        _ => date(max).is_some_and(|max| date(min).unwrap_or_else(|| today().0) > max),
    };
    if reversed {
        return Err(Error::invalid(Reason::LimitsReversed).on("maximum"));
    }
    Ok(())
}

/// The first and the last day that it can be now, depending on where people are.
fn today() -> (NaiveDate, NaiveDate) {
    let now = Utc::now();
    let day = |hours| (now + TimeDelta::hours(hours)).date_naive();
    (day(-12), day(14))
}

/// Time left to check values.
pub struct Budget(Duration);

impl Budget {
    pub fn new(time: Duration) -> Self {
        Self(time)
    }

    pub fn is_spent(&self) -> bool {
        self.0.is_zero()
    }
}

/// Whether a value was just typed, or is in a record since some time.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum When {
    Typed,
    /// Nobody knows which day.
    Before,
}

/// What a property asks of its values.
pub enum Rule<'a> {
    Norm(&'a Norm),
    Number(Option<f64>, Option<f64>),
    Date(&'a Option<Value>, &'a Option<Value>),
}

impl<'a> Rule<'a> {
    /// `norm` is that of the property, if it has one.
    pub fn of(field: &'a Field, norm: Option<&'a Norm>) -> Option<Self> {
        if let Some(norm) = norm {
            norm.prepare();
            return Some(Self::Norm(norm));
        }
        if field.minimum.is_none() && field.maximum.is_none() {
            return None;
        }
        let number = |limit: &Option<Value>| limit.as_ref().and_then(Value::as_f64);
        match field.field_type {
            FieldType::Number => Some(Self::Number(number(&field.minimum), number(&field.maximum))),
            FieldType::Date => Some(Self::Date(&field.minimum, &field.maximum)),
            _ => None,
        }
    }

    /// The value as it is to be kept, or why it is refused.
    pub fn check(&self, value: &Value, when: When, budget: &mut Budget) -> Result<Value, Reason> {
        match self {
            Self::Norm(norm) => {
                if budget.is_spent() {
                    return Err(Reason::NormTooSlow);
                }
                let start = Instant::now();
                let checked = value.as_str().and_then(|text| norm.check(text));
                budget.0 = budget.0.saturating_sub(start.elapsed());
                let kept = checked.map(|text| text.into_owned().into());
                kept.ok_or_else(|| norm.refusal())
            }
            Self::Number(min, max) => {
                let number = value.as_f64().ok_or(Reason::NumberExpected)?;
                if min.is_some_and(|min| number < min) || max.is_some_and(|max| number > max) {
                    let (min, max) = (*min, *max);
                    return Err(Reason::NumberOutOfRange { min, max });
                }
                Ok(value.clone())
            }
            Self::Date(min, max) => {
                let typed = date(value).ok_or(Reason::DateExpected)?;
                let (first, last) = today();
                let early = min.as_ref().is_some_and(|min| match date(min) {
                    Some(min) => typed < min,
                    // It was not too early when someone typed it.
                    None => when == When::Typed && typed < first,
                });
                let late = max
                    .as_ref()
                    .is_some_and(|max| typed > date(max).unwrap_or(last));
                if early || late {
                    let text = |limit: &Option<Value>| Some(limit.as_ref()?.as_str()?.to_owned());
                    let (min, max) = (text(min), text(max));
                    return Err(Reason::DateOutOfRange { min, max });
                }
                Ok(value.clone())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrong(pattern: &str) -> PatternProblem {
        match compile(pattern) {
            Err(Reason::PatternSyntax { problem }) => problem,
            other => panic!("{pattern}: {other:?}"),
        }
    }

    #[test]
    fn an_expression_is_about_the_whole_value() {
        let contract = "CT-[0-9]{4}-[0-9]{4}";
        assert!(accepts(contract, " CT-2026-0042 ").unwrap());
        assert!(!accepts(contract, "CT-26-42").unwrap());
        assert!(!accepts(contract, "x CT-2026-0042").unwrap());
        // Neither a choice nor lines change this.
        assert!(!accepts("a|b", "ab").unwrap());
        assert!(!accepts("(?m)^a$", "a\nb").unwrap());
        assert!(!accepts("a*", &"a".repeat(MAX_LENGTH + 1)).unwrap());
    }

    #[test]
    fn a_wrong_expression_says_why() {
        use PatternProblem::*;
        for (pattern, why) in [
            ("CT-[0-9{4}", ClassUnclosed),
            ("(a", GroupUnclosed),
            ("a)|(?:b", GroupUnopened),
            ("a{4", Repetition),
            ("a{x}", Repetition),
            ("*a", NothingToRepeat),
            ("[z-a]", Range),
            (r"\y", Escape),
            (r"\p{Klingon}", Escape),
            ("(?=a)b", Unsupported),
            (r"(a)\1", Unsupported),
            ("(?z)a", Other),
            // Its comment would hide what is put around.
            ("(?x)a # b", Other),
        ] {
            assert_eq!(wrong(pattern), why, "{pattern}");
        }
        let deep = format!("{}a{}", "(".repeat(60), ")".repeat(60));
        assert_eq!(wrong(&deep), Other);
        for big in [r"(\w{100}){100}", "((a{100}){100}){100}"] {
            assert!(matches!(compile(big), Err(Reason::PatternTooBig)), "{big}");
        }
        assert!(accepts(r"[\w ]{2,50}", "Brasserie du Port").unwrap());
    }

    #[test]
    fn the_norms_of_the_crm() {
        let kept = |key: &str, text| native(&format!("schemas.{key}"), text).map(Cow::into_owned);
        for (key, typed, expected) in [
            ("email", "Claire@Example.com", "claire@example.com"),
            (
                "website",
                "https://www.example.com/a?b=c",
                "https://www.example.com/a?b=c",
            ),
            ("website", "norélia.fr", "norélia.fr"),
            ("siren", "732 829 320", "732829320"),
            ("siret", "732 829 320 00074", "73282932000074"),
            // La Poste.
            ("siret", "356 000 000 00048", "35600000000048"),
            ("siret", "35600000049837", "35600000049837"),
            (
                "iban",
                "fr14 2004 1010 0505 0001 3m02 606",
                "FR1420041010050500013M02606",
            ),
            (
                "iban",
                "DE89 3704 0044 0532 0130 00",
                "DE89370400440532013000",
            ),
            ("vat_number", "FR 83 404 833 048", "FR83404833048"),
            ("vat_number", "ie1234567fa", "IE1234567FA"),
        ] {
            assert_eq!(kept(key, typed).as_deref(), Some(expected), "{key} {typed}");
        }
        for (key, typed) in [
            ("email", "claire"),
            ("email", "claire@norelia"),
            ("website", "norelia"),
            ("website", "ftp://example.com"),
            ("website", "example.com/a b"),
            ("siren", "732829321"),
            ("siren", "73282932"),
            ("siret", "73282932000075"),
            ("siret", "732 829 320"),
            ("iban", "FR14 2004 1010 0505 0001 3M02 607"),
            ("iban", "FR14"),
            ("vat_number", "404833048"),
            ("vat_number", "GR123456789"),
            ("unknown", "a"),
        ] {
            assert_eq!(kept(key, typed), None, "{key} {typed}");
        }
    }

    #[test]
    fn limits_make_sense() {
        let check = |field_type, min: &str, max: &str| {
            let read = |text: &str| Some(serde_json::from_str(text).unwrap());
            let (mut min, mut max) = (read(min), read(max));
            clean_limits(field_type, &mut min, &mut max).is_ok() && check_order(&min, &max).is_ok()
        };
        assert!(check(FieldType::Number, "1", "1.5"));
        assert!(!check(FieldType::Number, "2", "1.5"));
        assert!(!check(FieldType::Number, "\"1\"", "2"));
        assert!(!check(FieldType::Text, "1", "2"));
        let (past, future) = ("\"2020-01-01\"", "\"2999-01-01\"");
        assert!(check(FieldType::Date, past, "\"today\""));
        assert!(check(FieldType::Date, "\"today\"", future));
        // Nothing is possible yet, but something will be.
        assert!(check(FieldType::Date, future, "\"today\""));
        assert!(!check(FieldType::Date, "\"today\"", past));
        assert!(!check(FieldType::Date, future, past));
        assert!(!check(FieldType::Date, "\"tomorrow\"", future));
    }
}
