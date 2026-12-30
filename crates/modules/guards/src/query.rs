//! The SQL of a guard. There is a single one, whatever the question: whether a
//! saved record meets it, whether one being typed does, or which ones do in a
//! long list. Only the place where the values are read differs. This is why the
//! answers always agree: nothing else ever evaluates a guard.
//!
//! Every value is in one parameter, a JSON object. Only names of tables and
//! columns, from the code or in [a-z0-9_], are in the text.

use std::cell::{Cell, RefCell};

use crm_kernel::Context;
use crm_kernel::records::{RecordType, Way};
use serde_json::{Value, json};
use sqlx::types::Json;
use uuid::Uuid;

use crate::Reason;
use crate::information::{Catalogue, Information, Kind, Place, property_key, read};
use crate::model::{Comparison, Condition, Group, Guard, Matching, Quantity};

/// The condition of a guard, for a query of a module on its own records.
pub struct Filter {
    pub sql: String,
    /// To bind to the parameter whose number was given.
    pub input: Json<Value>,
}

impl Filter {
    /// Always met: for a query that can do without any guard.
    pub fn none(parameter: usize) -> Self {
        Self {
            sql: format!("${parameter}::jsonb IS NOT NULL"),
            input: Json(Value::Null),
        }
    }
}

/// What a guard is asked about.
#[derive(Clone, Copy)]
pub enum Subject<'a> {
    /// A record as it is saved.
    Saved(Uuid),
    /// A record as it is being typed, in the form that the API gives: columns,
    /// `extended` for the properties, and its linked rows by name. It has an
    /// `id` if it exists already: its relations are those that are saved.
    Draft(&'a Value),
}

/// A place where the values of a record are read.
#[derive(Clone, Copy)]
enum Source<'a> {
    /// A row of the query, under this name.
    Row(&'a str),
    /// The other record, whose id is in the parameter.
    Other,
    Draft,
}

/// Values in SQL.
enum Operand {
    /// One expression, NULL if there is none.
    One(String),
    /// A query that gives any number of them, in the column `v`, never NULL.
    Any(String),
}

/// Makes the SQL for one parameter.
pub struct Query<'a> {
    catalogue: &'a Catalogue,
    ctx: &'a Context,
    /// How the text names the parameter.
    input: String,
    /// Type of the other record.
    other: Option<&'a str>,
    values: RefCell<Vec<Value>>,
    names: Cell<usize>,
}

/// What the screen shows of a condition that was tried.
pub enum Asked {
    Met,
    /// Related records: all of them, and those that meet the conditions.
    Found,
    Matching,
}

type Sql = Result<String, Reason>;

impl<'a> Query<'a> {
    /// `parameter` is the number of the one to bind [`Query::input`] to.
    pub fn new(
        catalogue: &'a Catalogue,
        ctx: &'a Context,
        other: Option<&'a str>,
        parameter: usize,
    ) -> Self {
        Self {
            catalogue,
            ctx,
            input: format!("${parameter}::jsonb"),
            other,
            values: RefCell::default(),
            names: Cell::new(0),
        }
    }

    /// Once all the SQL is made.
    pub fn input(&self, other: Option<Uuid>, draft: Option<&Value>) -> Json<Value> {
        Json(json!({
            "values": *self.values.borrow(),
            "me": self.ctx.user_id(),
            "other": other,
            "draft": draft,
        }))
    }

    /// The whole condition, for the rows called `row`.
    pub fn row(&self, guard: &Guard, row: &str) -> Sql {
        self.all(guard, Source::Row(row))
    }

    pub fn draft(&self, guard: &Guard) -> Sql {
        self.all(guard, Source::Draft)
    }

    fn all(&self, guard: &Guard, source: Source) -> Sql {
        let Group {
            matching,
            conditions,
        } = &*guard.definition;
        self.group(&guard.object, *matching, conditions, source)
    }

    /// Never NULL, like all those that follow.
    fn group(
        &self,
        object: &str,
        matching: Matching,
        conditions: &[Condition],
        source: Source,
    ) -> Sql {
        let conditions = conditions.iter();
        let parts: Vec<String> = conditions
            .map(|condition| self.condition(object, condition, source))
            .collect::<Result<_, _>>()?;
        Ok(match (matching, parts.is_empty()) {
            (_, true) => "true".to_owned(),
            (Matching::All, _) => format!("({})", parts.join(" AND ")),
            (Matching::Any, _) => format!("({})", parts.join(" OR ")),
        })
    }

    fn condition(&self, object: &str, condition: &Condition, source: Source) -> Sql {
        match condition {
            Condition::Field {
                field,
                is,
                value,
                other,
            } => {
                let information = self.catalogue.information(object, field)?;
                let ours = self.operand(object, information, source)?;
                let theirs = match other {
                    Some(key) => {
                        let object = self.other.ok_or(Reason::NoOtherRecord)?;
                        let information = self.catalogue.information(object, key)?;
                        self.operand(object, information, Source::Other)?
                    }
                    // Those that have several values take them by themselves.
                    None if matches!(is, Comparison::Between | Comparison::OneOf) => {
                        Operand::One("NULL".to_owned())
                    }
                    None => Operand::One(self.value(information.kind, value.as_ref(), "")),
                };
                Ok(self.compare(information, *is, &ours, &theirs, value.as_ref()))
            }
            Condition::Group {
                matching,
                conditions,
            } => self.group(object, *matching, conditions, source),
            Condition::Related {
                quantity, least, ..
            } => {
                let Some(from) = self.related(object, condition, source, true)? else {
                    // Those that the person may not see do not count.
                    let none = *quantity == Quantity::None;
                    return Ok(none.to_string());
                };
                Ok(match quantity {
                    Quantity::Some => format!("EXISTS (SELECT {from})"),
                    Quantity::None => format!("NOT EXISTS (SELECT {from})"),
                    Quantity::AtLeast => {
                        let least = least.unwrap_or(1);
                        format!("(SELECT count(DISTINCT r.id) {from}) >= {least}")
                    }
                })
            }
        }
    }

    /// The related records, called `r`: what follows SELECT. Only those that
    /// meet the conditions, or all of them. `None` if the person may not see
    /// this type of record.
    fn related(
        &self,
        object: &str,
        condition: &Condition,
        source: Source,
        matching_only: bool,
    ) -> Result<Option<String>, Reason> {
        let Condition::Related {
            relation,
            matching,
            conditions,
            ..
        } = condition
        else {
            return Ok(None);
        };
        let relation = self.catalogue.relation(object, relation)?;
        let to = self.catalogue.record(relation.to)?;
        // Even then, it has to mean something.
        let met = self.group(relation.to, *matching, conditions, Source::Row("r"))?;
        if !self.sees(to) {
            return Ok(None);
        }
        let table = to.object.table;
        let id = self.column(source, self.catalogue.record(object)?, "id");
        let from = match relation.way {
            Way::Column(column) => {
                let id = self.column(source, self.catalogue.record(object)?, column);
                format!("FROM {table} r WHERE r.id = {id}")
            }
            Way::Back(column) => format!("FROM {table} r WHERE r.\"{column}\" = {id}"),
            Way::Table { name, from, to } => format!(
                "FROM {name} l JOIN {table} r ON r.id = l.\"{to}\" WHERE l.\"{from}\" = {id}"
            ),
        };
        let met = if matching_only { &met } else { "true" };
        Ok(Some(format!("{from} AND r.archived_at IS NULL AND {met}")))
    }

    fn sees(&self, record: &RecordType) -> bool {
        self.ctx.allows(read(record))
    }

    /// The id of a record, or of one that it leads to.
    fn column(&self, source: Source, record: &RecordType, column: &str) -> String {
        match source {
            Source::Row(row) => format!("{row}.\"{column}\""),
            Source::Other => self.of_other(record, column),
            Source::Draft => self.typed(&format!("'{{draft,{column}}}'"), "uuid"),
        }
    }

    fn of_other(&self, record: &RecordType, column: &str) -> String {
        let (table, input) = (record.object.table, &self.input);
        format!("(SELECT o.\"{column}\" FROM {table} o WHERE o.id = ({input} ->> 'other')::uuid)")
    }

    /// The text at a place of the parameter, if it is one of this type: what is
    /// being typed never makes a query fail.
    fn typed(&self, path: &str, sql: &str) -> String {
        let text = format!("NULLIF({} #>> {path}, '')", self.input);
        cast(&text, sql)
    }

    /// The values of an information of a record.
    fn operand(
        &self,
        object: &str,
        information: &Information,
        source: Source,
    ) -> Result<Operand, Reason> {
        let record = self.catalogue.record(object)?;
        let sql = information.kind.sql();
        if matches!(source, Source::Other) && !self.sees(record) {
            return Ok(Operand::One(format!("NULL::{sql}")));
        }
        Ok(match (&information.place, source) {
            (Place::Column(column), Source::Row(row)) => Operand::One(format!("{row}.{column}")),
            (Place::Column(column), Source::Other) => {
                Operand::One(self.of_other(record, column.trim_matches('"')))
            }
            (Place::Column(_), Source::Draft) => {
                Operand::One(self.typed(&draft_path(information), sql))
            }
            (
                Place::Rows {
                    table,
                    owner,
                    column,
                },
                Source::Row(_) | Source::Other,
            ) => {
                let id = match source {
                    Source::Row(row) => format!("{row}.id"),
                    _ => format!("({} ->> 'other')::uuid", self.input),
                };
                Operand::Any(format!(
                    "SELECT i.{column} AS v FROM {table} i WHERE i.{owner} = {id}"
                ))
            }
            (Place::Rows { .. }, Source::Draft) => {
                let path = draft_path(information);
                let list = format!("{} #> {path}", self.input);
                let value = match information.kind {
                    Kind::Rows => "d.v".to_owned(),
                    _ => cast("NULLIF(d.v #>> '{}', '')", sql),
                };
                Operand::Any(format!(
                    "SELECT v FROM (
                         SELECT {value} AS v FROM jsonb_array_elements(
                             CASE jsonb_typeof({list}) WHEN 'array' THEN {list} ELSE '[]' END
                         ) d (v)
                     ) typed WHERE v IS NOT NULL"
                ))
            }
        })
    }

    /// A value of the guard, or an item of it: `->> 0`.
    fn value(&self, kind: Kind, value: Option<&Value>, item: &str) -> String {
        let Some(value) = value else {
            return "NULL".to_owned();
        };
        let mut values = self.values.borrow_mut();
        values.push(value.clone());
        let i = values.len() - 1;
        let (input, sql) = (&self.input, kind.sql());
        match item {
            "" => format!("({input} -> 'values' ->> {i})::{sql}"),
            _ => format!("({input} -> 'values' -> {i} {item})::{sql}"),
        }
    }

    fn compare(
        &self,
        information: &Information,
        is: Comparison,
        ours: &Operand,
        theirs: &Operand,
        value: Option<&Value>,
    ) -> String {
        let kind = information.kind;
        // Two texts that only differ by case, accents or spaces are the same, as
        // for the names of the properties.
        let plain = |x: &str| match kind {
            Kind::Text => format!("schemas.plain_label({x})"),
            _ => x.to_owned(),
        };
        // One of our values, with one of theirs.
        let both = |met: &dyn Fn(&str, &str) -> String| {
            self.any(ours, &|a| self.any(theirs, &|b| met(&plain(a), &plain(b))))
        };
        match is {
            Comparison::Is => both(&|a, b| format!("{a} = {b}")),
            Comparison::IsNot => format!(
                "({} AND {} AND NOT {})",
                self.filled(ours),
                self.filled(theirs),
                both(&|a, b| format!("{a} = {b}"))
            ),
            Comparison::Contains => both(&|a, b| format!("strpos({a}, {b}) > 0")),
            Comparison::Above => both(&|a, b| format!("{a} > {b}")),
            Comparison::Below => both(&|a, b| format!("{a} < {b}")),
            Comparison::Between => {
                let from = self.value(kind, value, "->> 0");
                let to = self.value(kind, value, "->> 1");
                self.any(ours, &|a| format!("{a} BETWEEN {from} AND {to}"))
            }
            Comparison::OneOf => {
                let i = self.values.borrow().len();
                self.values.borrow_mut().extend(value.cloned());
                let input = &self.input;
                let among = format!("SELECT jsonb_array_elements_text({input} -> 'values' -> {i})");
                self.any(ours, &|a| format!("{a} IN ({among})"))
            }
            Comparison::Within => {
                let list = information.list.as_deref().unwrap_or_default();
                let keys = match theirs {
                    Operand::One(key) => format!("ARRAY[{key}]"),
                    Operand::Any(keys) => format!("ARRAY({keys})"),
                };
                let below = format!("SELECT schemas.values_below('{list}', {keys})");
                self.any(ours, &|a| format!("{a} IN ({below})"))
            }
            Comparison::Me => {
                let me = format!("({} ->> 'me')::uuid", self.input);
                self.any(ours, &|a| format!("{a} = {me}"))
            }
            Comparison::Empty => format!("NOT {}", self.filled(ours)),
            Comparison::Filled => self.filled(ours),
        }
    }

    /// Whether one of these values meets something.
    fn any(&self, operand: &Operand, met: &dyn Fn(&str) -> String) -> String {
        match operand {
            Operand::One(value) => format!("COALESCE({}, false)", met(value)),
            Operand::Any(values) => {
                let n = self.names.get();
                self.names.set(n + 1);
                let met = met(&format!("s{n}.v"));
                format!("EXISTS (SELECT FROM ({values}) s{n} WHERE {met})")
            }
        }
    }

    fn filled(&self, operand: &Operand) -> String {
        match operand {
            Operand::One(value) => format!("({value} IS NOT NULL)"),
            Operand::Any(values) => format!("EXISTS ({values})"),
        }
    }

    /// What tells why a row meets the guard or not: one expression for each
    /// condition, then those inside, in order. All of them are JSON.
    pub fn explained(&self, guard: &Guard, row: &str) -> Result<Vec<(Asked, String)>, Reason> {
        let mut found = vec![(Asked::Met, self.row(guard, row)?)];
        self.explain(&guard.object, &guard.definition.conditions, row, &mut found)?;
        Ok(found)
    }

    fn explain(
        &self,
        object: &str,
        conditions: &[Condition],
        row: &str,
        found: &mut Vec<(Asked, String)>,
    ) -> Result<(), Reason> {
        let source = Source::Row(row);
        for condition in conditions {
            found.push((Asked::Met, self.condition(object, condition, source)?));
            match condition {
                Condition::Field { .. } => {}
                Condition::Group { conditions, .. } => {
                    self.explain(object, conditions, row, found)?;
                }
                Condition::Related { .. } => {
                    for (asked, matching) in [(Asked::Found, false), (Asked::Matching, true)] {
                        let count = match self.related(object, condition, source, matching)? {
                            Some(from) => format!("(SELECT count(DISTINCT r.id) {from})"),
                            None => "0".to_owned(),
                        };
                        found.push((asked, count));
                    }
                }
            }
        }
        Ok(())
    }
}

fn draft_path(information: &Information) -> String {
    match property_key(&information.key) {
        Some(key) => format!("'{{draft,extended,{key}}}'"),
        None => format!("'{{draft,{}}}'", information.key),
    }
}

/// The other way round, PostgreSQL would convert the parameter before it looks at
/// the condition.
fn cast(text: &str, sql: &str) -> String {
    match sql {
        "text" => text.to_owned(),
        _ => format!("(CASE WHEN pg_input_is_valid({text}, '{sql}') THEN {text} END)::{sql}"),
    }
}
