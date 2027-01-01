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
}

/// `object` is a type of record or an event, and `other` a type of record.
pub fn check(
    catalogue: &Catalogue,
    object: &str,
    other: Option<&str>,
    definition: &mut Group,
) -> Checked<()> {
    if let Err(reason) = catalogue.knows(object) {
        return refuse("object", reason);
    }
    if let Some(Err(reason)) = other.map(|other| catalogue.record(other)) {
        return refuse("other", reason);
    }
    let mut checker = Checker {
        catalogue,
        other,
        count: 0,
    };
    checker.group(object, &mut definition.conditions, "definition", 1)
}

impl Checker<'_> {
    fn group(
        &mut self,
        object: &str,
        conditions: &mut [Condition],
        path: &str,
        level: usize,
    ) -> Checked<()> {
        if level > MAX_LEVELS {
            return refuse(path, Reason::TooManyGroupLevels { max: MAX_LEVELS });
        }
        if conditions.is_empty() {
            return refuse(path, Reason::NoCondition);
        }
        for (i, condition) in conditions.iter_mut().enumerate() {
            let path = format!("{path}.conditions[{i}]");
            self.count(&path)?;
            match condition {
                Condition::Field { .. } => {
                    self.field(self.catalogue.all_of(object), condition, &path)?;
                }
                Condition::Group { conditions, .. } => {
                    self.group(object, conditions, &path, level + 1)?;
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
                        Err(reason) => return refuse(format!("{path}.relation"), reason),
                    };
                    let counted = *quantity == Quantity::AtLeast;
                    let suited = least.is_none_or(|least| (1..=MAX_LEAST).contains(&least));
                    if least.is_some() != counted || !suited {
                        return refuse(format!("{path}.least"), Reason::UnsuitedValue);
                    }
                    self.related(there, conditions, &path)?;
                }
            }
        }
        Ok(())
    }

    /// Conditions on what a relation leads to: its own information.
    fn related(
        &mut self,
        there: &[Information],
        conditions: &mut [Condition],
        path: &str,
    ) -> Checked<()> {
        for (i, condition) in conditions.iter_mut().enumerate() {
            let path = format!("{path}.conditions[{i}]");
            self.count(&path)?;
            match condition {
                Condition::Field { .. } => self.field(there, condition, &path)?,
                Condition::Group { .. } => return refuse(path, Reason::GroupInRelation),
                Condition::Related { .. } => return refuse(path, Reason::ChainedRelations),
            }
        }
        Ok(())
    }

    fn count(&mut self, path: &str) -> Checked<()> {
        self.count += 1;
        if self.count > MAX_CONDITIONS {
            let max = MAX_CONDITIONS;
            return refuse(path, Reason::TooManyConditions { max });
        }
        Ok(())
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
            let theirs = match information::find(self.catalogue.all_of(object), key) {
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
    };
    let checked = checker.value(information, value, "");
    checked.map_err(|refused| refused.reason)
}

fn choices(information: &Information) -> impl Iterator<Item = &'static str> {
    information.choices.iter().map(|choice| choice.key)
}
