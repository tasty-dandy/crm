//! The SQL of a guard. There is a single one, whatever the question: whether a
//! saved record meets it, whether one being typed does, or which ones do in a
//! long list. Only the place where the values are read differs. This is why the
//! answers always agree: nothing else ever evaluates a guard.
//!
//! Every value is in one parameter, a JSON object. Only names of tables and
//! columns, from the code or in [a-z0-9_], are in the text.

use std::cell::{Cell, RefCell};

use crm_kernel::Context;
use crm_kernel::masks::HIDDEN;
use crm_kernel::measures;
use crm_kernel::records::Way;
use serde_json::{Map, Value, json};
use sqlx::types::Json;
use uuid::Uuid;

use crate::Reason;
use crate::information::{self, Catalogue, Information, Kind, Link, Place, Via, read};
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
    /// `extended` for the properties, and its linked rows by name.
    /// It has an `id` if it exists already: what is not typed is as it was saved.
    Draft(&'a Value),
    /// What an event of the tenant says, by key of field.
    Sent(&'a Map<String, Value>),
}

/// A place where the values of a record are read.
#[derive(Clone, Copy)]
enum Source<'a> {
    /// A row of the query, under this name.
    Row(&'a str),
    /// The other record, whose id is in the parameter, in this table.
    Other(&'a str),
    /// The one being typed.
    Draft(&'a Value),
    /// A linked row being typed, whose JSON is in this expression.
    Item(&'a str),
}

/// What conditions are on.
#[derive(Clone, Copy)]
struct About<'a> {
    /// The type of record that relations start from.
    object: &'a str,
    information: &'a [Information],
}

/// Values in SQL.
enum Operand {
    /// One expression, NULL if there is none.
    One(String),
    /// A query that gives any number of them, in the column `v`, never NULL.
    Any(String),
}

/// What follows SELECT, for what a relation leads to.
struct Related {
    from: String,
    distinct: bool,
}

impl Related {
    fn count(&self) -> String {
        let what = if self.distinct { "DISTINCT r.id" } else { "*" };
        format!("(SELECT count({what}) {})", self.from)
    }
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

    /// How the SQL names what [`Query::input`] gives.
    pub fn parameter(&self) -> &str {
        &self.input
    }

    /// The whole condition, for the rows called `row`.
    pub fn row(&self, guard: &Guard, row: &str) -> Sql {
        self.all(guard, Source::Row(row))
    }

    /// The same for what a list is asked about its records: each information has this value.
    pub fn with(&self, object: &str, values: Vec<(String, Value)>, row: &str) -> Sql {
        let conditions = values.into_iter().map(|(field, value)| Condition::Field {
            field,
            is: Comparison::Is,
            value: Some(value),
            other: None,
            case_sensitive: false,
            accent_sensitive: false,
        });
        let conditions: Vec<_> = conditions.collect();
        self.group(
            self.about(object),
            Matching::All,
            &conditions,
            Source::Row(row),
        )
    }

    pub fn draft(&self, guard: &Guard, draft: &Value) -> Sql {
        self.all(guard, Source::Draft(draft))
    }

    fn all(&self, guard: &Guard, source: Source) -> Sql {
        let Group {
            matching,
            conditions,
        } = &*guard.definition;
        self.group(self.about(&guard.object), *matching, conditions, source)
    }

    fn about<'b>(&'b self, object: &'b str) -> About<'b> {
        About {
            object,
            information: self.catalogue.known_of(object),
        }
    }

    /// Never NULL, like all those that follow.
    fn group(
        &self,
        about: About,
        matching: Matching,
        conditions: &[Condition],
        source: Source,
    ) -> Sql {
        let conditions = conditions.iter();
        let parts: Vec<String> = conditions
            .map(|condition| self.condition(about, condition, source))
            .collect::<Result<_, _>>()?;
        Ok(match (matching, parts.is_empty()) {
            (_, true) => "true".to_owned(),
            (Matching::All, _) => format!("({})", parts.join(" AND ")),
            (Matching::Any, _) => format!("({})", parts.join(" OR ")),
        })
    }

    fn condition(&self, about: About, condition: &Condition, source: Source) -> Sql {
        match condition {
            Condition::Field {
                field,
                is,
                value,
                other,
                case_sensitive,
                accent_sensitive,
            } => {
                let information = information::find(about.information, field)?;
                let ours = self.operand(information, source);
                let theirs = match other {
                    Some(key) => self.of_other(key)?,
                    // Those that have several values take them by themselves.
                    None if matches!(is, Comparison::Between | Comparison::OneOf) => {
                        Operand::One("NULL".to_owned())
                    }
                    None => Operand::One(self.value(information.kind, value.as_ref(), "")),
                };
                // Extra spaces never matter, as for the names of the properties.
                let text = match (case_sensitive, accent_sensitive) {
                    (false, false) => "schemas.plain_label",
                    (true, false) => "guards.cased_text",
                    (false, true) => "guards.accented_text",
                    (true, true) => "guards.exact_text",
                };
                Ok(self.compare(information, *is, text, &ours, &theirs, value.as_ref()))
            }
            Condition::Group {
                matching,
                conditions,
            } => self.group(about, *matching, conditions, source),
            Condition::Related {
                quantity, least, ..
            } => {
                let Some(there) = self.related(about, condition, source, true)? else {
                    // Those that the person may not see do not count.
                    let none = *quantity == Quantity::None;
                    return Ok(none.to_string());
                };
                Ok(match quantity {
                    Quantity::Some => format!("EXISTS (SELECT {})", there.from),
                    Quantity::None => format!("NOT EXISTS (SELECT {})", there.from),
                    Quantity::AtLeast => format!("{} >= {}", there.count(), least.unwrap_or(1)),
                })
            }
        }
    }

    /// What a relation leads to. Only what meets the conditions, or all of it.
    /// `None` if the person may not see these records.
    fn related(
        &self,
        about: About,
        condition: &Condition,
        source: Source,
        matching_only: bool,
    ) -> Result<Option<Related>, Reason> {
        let Condition::Related {
            relation,
            matching,
            conditions,
            ..
        } = condition
        else {
            return Ok(None);
        };
        let link = self.catalogue.link(about.object, relation)?;
        let (from, each) = match &link.via {
            Via::Records { table, way, .. } => {
                (self.records(table, *way, source), Source::Row("r"))
            }
            Via::Rows { table, owner } => match source {
                Source::Draft(draft) if draft[link.key].is_array() => {
                    let input = &self.input;
                    let items =
                        format!("jsonb_array_elements({input} #> '{{draft,{}}}')", link.key);
                    (
                        format!("FROM {items} r (v) WHERE true"),
                        Source::Item("r.v"),
                    )
                }
                _ => {
                    let id = self.column(source, "id");
                    let from = format!("FROM {table} r WHERE r.\"{owner}\" = {id}");
                    (from, Source::Row("r"))
                }
            },
            Via::Owner { table, column } => match source {
                // Both are being typed.
                Source::Draft(draft) if draft[link.key].is_object() => {
                    let record = format!("{} #> '{{draft,{}}}'", self.input, link.key);
                    let from = format!("FROM (SELECT {record}) r (v) WHERE true");
                    (from, Source::Item("r.v"))
                }
                _ => {
                    let id = self.column(source, column);
                    let from = format!("FROM {table} r WHERE r.id = {id}");
                    (from, Source::Row("r"))
                }
            },
        };
        let inside = About {
            object: about.object,
            information: &link.information,
        };
        // Even for those that are not seen, it has to mean something.
        let met = self.group(inside, *matching, conditions, each)?;
        if !self.sees(link) {
            return Ok(None);
        }
        let met = if matching_only { &met } else { "true" };
        let allowed = match link.via {
            Via::Records { read, .. } => self.catalogue.allowed(read),
            Via::Rows { .. } | Via::Owner { .. } => None,
        };
        let allowed = allowed.map_or_else(String::new, |allowed| format!(" AND {allowed}"));
        Ok(Some(Related {
            from: format!("{from} AND {met}{allowed}"),
            // Two rows can link the same records.
            distinct: matches!(link.via, Via::Records { .. }),
        }))
    }

    /// Those that a relation leads to, called `r`, and what links them, `l`.
    fn records(&self, table: &str, way: Way, source: Source) -> String {
        let from = match way {
            Way::Column(column) => {
                let id = self.column(source, column);
                format!("FROM {table} r WHERE r.id = {id}")
            }
            Way::Back(column) => {
                let id = self.column(source, "id");
                format!("FROM {table} r WHERE r.\"{column}\" = {id}")
            }
            Way::Table { name, from, to } => {
                let id = self.column(source, "id");
                format!(
                    "FROM {name} l JOIN {table} r ON r.id = l.\"{to}\" WHERE l.\"{from}\" = {id}"
                )
            }
        };
        let seen = self.catalogue.seen(table, "r");
        let seen = seen.map_or_else(String::new, |seen| format!(" AND {seen}"));
        format!("{from} AND r.archived_at IS NULL{seen}")
    }

    fn sees(&self, link: &Link) -> bool {
        match link.via {
            Via::Records { read, .. } => self.ctx.allows(read),
            Via::Rows { .. } | Via::Owner { .. } => true,
        }
    }

    /// The id of a record, or of one that it leads to.
    fn column(&self, source: Source, column: &str) -> String {
        self.single(source, column, column, "uuid")
    }

    /// The only value of a column. `key` is where it is in what is being typed.
    fn single(&self, source: Source, column: &str, key: &str, sql: &str) -> String {
        let input = &self.input;
        match source {
            Source::Row(row) => format!("{row}.\"{column}\""),
            Source::Other(table) => format!(
                "(SELECT o.\"{column}\" FROM {table} o WHERE o.id = ({input} ->> 'other')::uuid)"
            ),
            Source::Draft(_) => cast(&format!("NULLIF({input} #>> '{{draft,{key}}}', '')"), sql),
            Source::Item(item) => cast(&format!("NULLIF({item} #>> '{{{key}}}', '')"), sql),
        }
    }

    /// An information of the other record. Nothing if the person may not see it.
    fn of_other(&self, key: &str) -> Result<Operand, Reason> {
        let object = self.other.ok_or(Reason::NoOtherRecord)?;
        let information = information::find(self.catalogue.known_of(object), key)?;
        let record = self.catalogue.record(object)?;
        if !self.ctx.allows(read(record)) {
            return Ok(Operand::One(format!("NULL::{}", information.kind.sql())));
        }
        Ok(self.operand(information, Source::Other(record.object.table)))
    }

    /// The values of an information of a record. What is being typed never makes
    /// a query fail: it counts if it is of the right type.
    fn operand(&self, information: &Information, source: Source) -> Operand {
        let sql = information.kind.sql();
        let path = match &information.property {
            Some(property) => format!("extended,{}", property.key),
            None => information.key.clone(),
        };
        // Even while a record is typed, its links are those that are saved.
        let source = match information.of_link {
            true => Source::Row("l"),
            false => source,
        };
        match &information.place {
            Place::Column(column) => {
                let value = self.single(source, column, &path, sql);
                Operand::One(match information.masked() {
                    Some(masked) => self.unmasked(source, &masked.table, column, value),
                    None => value,
                })
            }
            Place::Measure(sql, _) => {
                // What is typed changes nothing there. A record being added has no id yet.
                let id = match source {
                    Source::Other(_) => format!("({} ->> 'other')::uuid", self.input),
                    _ => self.column(source, "id"),
                };
                Operand::One(measures::of(sql, &id))
            }
            Place::Rows {
                table,
                owner,
                column,
            } => match source {
                // Nothing typed about a linked table: it is as it was saved.
                Source::Draft(draft)
                    if information.kind != Kind::Rows || draft[&information.key].is_array() =>
                {
                    self.typed(information, &format!("{} -> 'draft'", self.input), &path)
                }
                Source::Item(item) => self.typed(information, item, &path),
                _ => {
                    let id = match source {
                        Source::Other(_) => format!("({} ->> 'other')::uuid", self.input),
                        _ => self.column(source, "id"),
                    };
                    Operand::Any(format!(
                        "SELECT i.{column} AS v FROM {table} i WHERE i.{owner} = {id}"
                    ))
                }
            },
        }
    }

    /// Whoever types does not see a masked value: when the mask is still there, it is the one
    /// that is saved.
    fn unmasked(&self, source: Source, table: &str, column: &str, value: String) -> String {
        if !matches!(source, Source::Draft(_) | Source::Item(_)) {
            return value;
        }
        let id = self.column(source, "id");
        format!(
            "(CASE WHEN {value} LIKE '{HIDDEN}%' THEN
                 (SELECT s.\"{column}\" FROM {table} s WHERE s.id = {id})
              ELSE {value} END)"
        )
    }

    /// Several values being typed, in the JSON of this expression.
    fn typed(&self, information: &Information, typed: &str, path: &str) -> Operand {
        let list = format!("({typed}) #> '{{{path}}}'");
        let value = match information.kind {
            Kind::Rows => "d.v".to_owned(),
            kind => cast("NULLIF(d.v #>> '{}', '')", kind.sql()),
        };
        Operand::Any(format!(
            "SELECT v FROM (
                 SELECT {value} AS v FROM jsonb_array_elements(
                     CASE jsonb_typeof({list}) WHEN 'array' THEN {list} ELSE '[]' END
                 ) d (v)
             ) typed WHERE v IS NOT NULL"
        ))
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
        // The function that gives what is compared of a text.
        text: &str,
        ours: &Operand,
        theirs: &Operand,
        value: Option<&Value>,
    ) -> String {
        let kind = information.kind;
        let plain = |x: &str| match kind {
            Kind::Text => format!("{text}({x})"),
            _ => x.to_owned(),
        };
        // One of our values, with one of theirs.
        let both = |met: &dyn Fn(&str, &str) -> String| {
            self.any(ours, &|a| self.any(theirs, &|b| met(&plain(a), &plain(b))))
        };
        match is {
            Comparison::Is => both(&|a, b| format!("{a} = {b}")),
            // One of several values, and not a part of a text.
            Comparison::Contains if kind != Kind::Text => both(&|a, b| format!("{a} = {b}")),
            Comparison::IsNot | Comparison::NotContains => format!(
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
                let among = format!(
                    "SELECT {} FROM jsonb_array_elements_text({input} -> 'values' -> {i}) o (v)",
                    plain("o.v")
                );
                self.any(ours, &|a| format!("{} IN ({among})", plain(a)))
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
                let me = match kind {
                    Kind::Team => format!(
                        "(SELECT p.team_id FROM kernel.members m
                          JOIN kernel.profiles p ON p.id = m.profile_id
                          WHERE m.user_id = {me})"
                    ),
                    _ => me,
                };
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
        let about = self.about(&guard.object);
        self.explain(about, &guard.definition.conditions, row, &mut found)?;
        Ok(found)
    }

    fn explain(
        &self,
        about: About,
        conditions: &[Condition],
        row: &str,
        found: &mut Vec<(Asked, String)>,
    ) -> Result<(), Reason> {
        let source = Source::Row(row);
        for condition in conditions {
            found.push((Asked::Met, self.condition(about, condition, source)?));
            match condition {
                Condition::Field { .. } => {}
                Condition::Group { conditions, .. } => {
                    self.explain(about, conditions, row, found)?;
                }
                Condition::Related { .. } => {
                    for (asked, matching) in [(Asked::Found, false), (Asked::Matching, true)] {
                        let count = match self.related(about, condition, source, matching)? {
                            Some(there) => there.count(),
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

/// The other way round, PostgreSQL would convert the parameter before it looks at
/// the condition.
fn cast(text: &str, sql: &str) -> String {
    match sql {
        "text" => text.to_owned(),
        _ => format!("(CASE WHEN pg_input_is_valid({text}, '{sql}') THEN {text} END)::{sql}"),
    }
}
