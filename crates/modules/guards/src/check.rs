//! Checks that a guard means something, and gives it a single form: saving it
//! twice gives exactly the same thing.

use chrono::{Datelike, NaiveDate};
use serde_json::Value;

use crate::Reason;
use crate::information::{self, Catalogue, Information, Kind};
use crate::model::{Comparison, Condition, Group, Quantity};

const MAX_LEVELS: usize = 3;
const MAX_CONDITIONS: usize = 100;
const MAX_TEXT: usize = 255;
const MAX_LEAST: u32 = 1_000;

/// What is refused, and where: `definition.conditions[1].value`.
#[derive(Debug)]
pub struct Refused {
    pub path: String,
    pub reason: Reason,
}

type Checked<T> = Result<T, Refused>;

fn refuse<T>(path: impl Into<String>, reason: Reason) -> Checked<T> {
    let path = path.into();
    Err(Refused { path, reason })
}

/// Where the conditions being checked are.
struct Checker<'a> {
    catalogue: &'a Catalogue,
    /// Type of the other record.
    other: Option<&'a str>,
    count: usize,
    /// So far.
    refused: Vec<Refused>,
}

/// `object` is a type of record or an event, and `other` a type of record.
pub fn check(
    catalogue: &Catalogue,
    object: &str,
    other: Option<&str>,
    definition: &mut Group,
) -> Checked<()> {
    let refused = check_all(catalogue, object, other, definition);
    refused.into_iter().next().map_or(Ok(()), Err)
}

/// Everything that is refused, in the order of the conditions.
pub fn check_all(
    catalogue: &Catalogue,
    object: &str,
    other: Option<&str>,
    definition: &mut Group,
) -> Vec<Refused> {
    let alone = |path: &str, reason| {
        let path = path.to_owned();
        vec![Refused { path, reason }]
    };
    if let Err(reason) = catalogue.knows(object) {
        return alone("object", reason);
    }
    if let Some(Err(reason)) = other.map(|other| catalogue.record(other)) {
        return alone("other", reason);
    }
    let mut checker = Checker {
        catalogue,
        other,
        count: 0,
        refused: Vec::new(),
    };
    checker.group(object, &mut definition.conditions, "definition", 1);
    checker.refused
}

impl Checker<'_> {
    fn refuse(&mut self, path: impl Into<String>, reason: Reason) {
        let path = path.into();
        self.refused.push(Refused { path, reason });
    }

    fn keep(&mut self, checked: Checked<()>) {
        self.refused.extend(checked.err());
    }

    fn group(&mut self, object: &str, conditions: &mut [Condition], path: &str, level: usize) {
        if level > MAX_LEVELS {
            return self.refuse(path, Reason::TooManyGroupLevels { max: MAX_LEVELS });
        }
        if conditions.is_empty() {
            return self.refuse(path, Reason::NoCondition);
        }
        for (i, condition) in conditions.iter_mut().enumerate() {
            let path = format!("{path}.conditions[{i}]");
            if !self.counts(&path) {
                return;
            }
            match condition {
                Condition::Field { .. } => {
                    let checked = self.field(self.catalogue.known_of(object), condition, &path);
                    self.keep(checked);
                }
                Condition::Group { conditions, .. } => {
                    self.group(object, conditions, &path, level + 1);
                }
                Condition::Related {
                    relation,
                    quantity,
                    least,
                    conditions,
                    ..
                } => {
                    let there = match self.catalogue.link(object, relation) {
                        Ok(link) => &link.information,
                        Err(reason) => {
                            self.refuse(format!("{path}.relation"), reason);
                            continue;
                        }
                    };
                    let counted = *quantity == Quantity::AtLeast;
                    let suited = least.is_none_or(|least| (1..=MAX_LEAST).contains(&least));
                    if least.is_some() != counted || !suited {
                        self.refuse(format!("{path}.least"), Reason::UnsuitedValue);
                    }
                    self.related(there, conditions, &path);
                }
            }
        }
    }

    /// Conditions on what a relation leads to: its own information.
    fn related(&mut self, there: &[Information], conditions: &mut [Condition], path: &str) {
        for (i, condition) in conditions.iter_mut().enumerate() {
            let path = format!("{path}.conditions[{i}]");
            if !self.counts(&path) {
                return;
            }
            match condition {
                Condition::Field { .. } => {
                    let checked = self.field(there, condition, &path);
                    self.keep(checked);
                }
                Condition::Group { .. } => self.refuse(path, Reason::GroupInRelation),
                Condition::Related { .. } => self.refuse(path, Reason::ChainedRelations),
            }
        }
    }

    /// Whether there are not too many of them so far. It is only refused once.
    fn counts(&mut self, path: &str) -> bool {
        self.count += 1;
        if self.count == MAX_CONDITIONS + 1 {
            let max = MAX_CONDITIONS;
            self.refuse(path, Reason::TooManyConditions { max });
        }
        self.count <= MAX_CONDITIONS
    }

    fn field(&self, all: &[Information], condition: &mut Condition, path: &str) -> Checked<()> {
        let Condition::Field {
            field,
            is,
            value,
            other,
            case_sensitive,
            accent_sensitive,
        } = condition
        else {
            return Ok(());
        };
        let information = match information::find(all, field) {
            Ok(information) => information,
            Err(reason) => return refuse(format!("{path}.field"), reason),
        };
        match information.suited(*is) {
            Some(same) => *is = same,
            None => return refuse(format!("{path}.is"), Reason::UnsuitedComparison),
        }
        // They mean nothing without two texts.
        let texts =
            information.kind == Kind::Text && !matches!(is, Comparison::Empty | Comparison::Filled);
        *case_sensitive &= texts;
        *accent_sensitive &= texts;
        let unsuited = |what: &str| refuse(format!("{path}.{what}"), Reason::UnsuitedValue);
        if let Some(key) = other {
            let path = format!("{path}.other");
            let Some(object) = self.other else {
                return refuse(path, Reason::NoOtherRecord);
            };
            let theirs = match information::find(self.catalogue.known_of(object), key) {
                Ok(theirs) => theirs,
                Err(reason) => return refuse(path, reason),
            };
            let alike = theirs.kind == information.kind
                && theirs.list == information.list
                && choices(theirs).eq(choices(information));
            let single = !matches!(
                is,
                Comparison::Between
                    | Comparison::OneOf
                    | Comparison::Me
                    | Comparison::Empty
                    | Comparison::Filled
            );
            return match value.is_none() && alike && single {
                true => Ok(()),
                false => unsuited("other"),
            };
        }
        match (is, value) {
            (Comparison::Me | Comparison::Empty | Comparison::Filled, None) => Ok(()),
            (Comparison::Me | Comparison::Empty | Comparison::Filled, Some(_)) => unsuited("value"),
            (_, None) => refuse(format!("{path}.value"), Reason::ValueNeeded),
            (Comparison::Between, Some(Value::Array(ends))) if ends.len() == 2 => {
                for end in ends {
                    self.value(information, end, path)?;
                }
                Ok(())
            }
            (Comparison::OneOf, Some(Value::Array(values))) if !values.is_empty() => {
                if values.len() > MAX_CONDITIONS {
                    return unsuited("value");
                }
                for i in 0..values.len() {
                    self.value(information, &mut values[i], path)?;
                    if values[..i].contains(&values[i]) {
                        return unsuited("value");
                    }
                }
                Ok(())
            }
            (Comparison::Between | Comparison::OneOf, Some(_)) => unsuited("value"),
            (_, Some(value)) => self.value(information, value, path),
        }
    }

    /// A single value. Cleans it up.
    fn value(&self, information: &Information, value: &mut Value, path: &str) -> Checked<()> {
        let path = format!("{path}.value");
        let suited = match (information.kind, &*value) {
            (Kind::Text, Value::String(text)) => {
                let text = text.trim();
                let fits = !text.is_empty()
                    && text.chars().count() <= MAX_TEXT
                    && !text.chars().any(char::is_control);
                let text = text.to_owned();
                *value = Value::String(text);
                fits
            }
            (Kind::Number, Value::Number(_)) | (Kind::Boolean, Value::Bool(_)) => true,
            (Kind::Duration, Value::Number(days)) => days.as_f64().is_some_and(|days| days >= 0.0),
            (Kind::Date, Value::String(text)) => match text.parse::<NaiveDate>() {
                Ok(date) if (1..=9999).contains(&date.year()) => {
                    *value = Value::String(date.to_string());
                    true
                }
                _ => false,
            },
            (Kind::Choice | Kind::Country | Kind::List | Kind::Tree, Value::String(key)) => {
                if !self.catalogue.has_value(information, key) {
                    let key = key.clone();
                    return refuse(path, Reason::UnknownListValue { key });
                }
                true
            }
            _ => false,
        };
        match suited {
            true => Ok(()),
            false => refuse(path, Reason::UnsuitedValue),
        }
    }
}

/// Whether an information can have this value. Cleans it up.
pub fn check_value(
    catalogue: &Catalogue,
    information: &Information,
    value: &mut Value,
) -> Result<(), Reason> {
    let checker = Checker {
        catalogue,
        other: None,
        count: 0,
        refused: Vec::new(),
    };
    let checked = checker.value(information, value, "");
    checked.map_err(|refused| refused.reason)
}

fn choices(information: &Information) -> impl Iterator<Item = &str> {
    information.choices.keys()
}
