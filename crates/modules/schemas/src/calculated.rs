//! The fields that are worked out from others: [`crate::formula`] reads what they are made of,
//! and this finds the values around each one, and keeps the results right.
//!
//! The result is in the column of the field, so that everything works as with any other. It is
//! worked out by the database, for many rows at once:
//! - when a record is saved, before its values are checked against the others;
//! - at the end of every operation, for what changed without going through that;
//! - soon after, by [`work`], for the records that read something that changed elsewhere. What
//!   has to be done waits in `schemas.to_compute`;
//! - for all the records, when the settings that count change, or the day does.
//!
//! The result is the same for everyone, whoever sees what it reads.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::sync::Arc;

use crm_kernel::conditions::{self, Asked, Condition};
use crm_kernel::culture::Labels;
use crm_kernel::events::{self, Column, EventType, Links};
use crm_kernel::measures::{self, Measure};
use crm_kernel::records::{RecordType, Way};
use crm_kernel::structure::{FieldKind, PartLook, Shown};
use crm_kernel::uses::{Setting, Usage};
use crm_kernel::{Error, Result, TenantTx};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use uuid::Uuid;

use crate::duplicates::EXTENDED;
use crate::formula::{self, Around, Kind, Piece, Read, Related, Rows, TODAY};
use crate::{Field, FieldType, Personal, Reason, links, store};

/// Rows worked out at once in the background.
const CHUNK: i64 = 500;
/// Calculations that can follow one another.
const MAX_CHAIN: usize = 5;
/// Who tells that a result changed after something else did.
const ACTOR: &str = events::WORKED_OUT;
/// The link from a row of a linked table to its record.
pub const OWNER: &str = "record";

/// A value that a formula can read.
#[derive(Clone, Debug)]
pub struct Operand {
    /// `name`, or `extended.size`.
    pub key: String,
    pub labels: Labels,
    pub kind: Kind,
    /// Of its table. Nothing for what is measured.
    pub column: String,
    /// The field, if the tenant added it.
    pub field: Option<Field>,
    /// What gives it from the id of the record, for what the modules work out about it: see
    /// [`measures`]. Only the record itself reads it, not those that lead to it.
    pub measured: Option<Arc<str>>,
}

/// A table that has properties, and what a formula finds there.
#[derive(Clone, Debug)]
pub struct Place {
    pub target: &'static str,
    /// Full name.
    pub table: &'static str,
    /// For a linked table: its column that leads to its record, and the table of this one.
    pub owner: Option<(&'static str, &'static str)>,
    /// One row at most for each record: what leads to the record leads to it too.
    pub single: bool,
    /// Several of its rows, as shown to people.
    pub names: Labels,
    /// Type of its records, or the name of the linked table: what guards are about.
    pub about: &'static str,
    pub operands: Vec<Operand>,
    pub ways: Vec<Lead>,
    columns: &'static [Column],
}

impl Place {
    /// The table of the records, whether these are its rows or belong to them.
    pub fn home(&self) -> &'static str {
        self.owner.map_or(self.table, |(_, table)| table)
    }

    /// The column that has the record which others lead to. None when nothing leads to its rows.
    pub fn arrival(&self) -> Option<&'static str> {
        match self.owner {
            None => Some("id"),
            Some((column, _)) => self.single.then_some(column),
        }
    }

    /// The column of a field of a form. `fields`: those that the tenant added.
    pub fn column<'a>(&'a self, key: &str, fields: &'a [Field]) -> Option<&'a str> {
        match key.strip_prefix(EXTENDED) {
            None => {
                let mut columns = self.columns.iter();
                columns.find(|one| one.key == key).map(|one| one.key)
            }
            Some(key) => {
                let mut fields = fields.iter();
                let field = fields.find(|one| one.key == key && one.archived_at.is_none());
                field
                    .filter(|one| !one.is_calculated())?
                    .column_name
                    .as_deref()
            }
        }
    }
}

/// A link to a single record.
#[derive(Clone, Debug)]
pub struct Lead {
    /// `account_id`, `extended.product`, or [`OWNER`].
    pub key: String,
    /// None for the record of a row.
    pub labels: Option<Labels>,
    pub column: String,
    /// The table there, by its full name.
    pub to: &'static str,
}

/// All that formulas can read, as it is now.
pub struct Book {
    pub records: Arc<[RecordType]>,
    fields: HashMap<String, Vec<Field>>,
    pub places: Vec<Place>,
}

impl Book {
    pub async fn read(tx: &mut TenantTx) -> Result<Self> {
        let records = tx.records().await?;
        let fields = store::fields_by_target(tx).await?;
        let mut measured = measures::all(tx).await?;
        let mut places = Vec::new();
        for record in records.iter() {
            let object = record.object;
            let Some(properties) = &object.properties else {
                continue;
            };
            let own = Own {
                records: &records,
                record,
                table: object.table,
                columns: object.fields,
                links: object.links,
                fields: fields.get(properties.target).map_or(&[], Vec::as_slice),
            };
            let mut operands = own.operands(record.table.fields);
            let measured = measured.remove(object.name).into_iter().flatten();
            operands.extend(measured.filter_map(of_measure));
            places.push(Place {
                target: properties.target,
                table: object.table,
                owner: None,
                single: false,
                names: record.table.names.into(),
                about: object.name,
                operands,
                ways: own.ways(),
                columns: object.fields,
            });
            for part in object.parts {
                let Some(properties) = &part.properties else {
                    continue;
                };
                let own = Own {
                    table: part.table,
                    columns: part.columns,
                    links: part.links,
                    fields: fields.get(properties.target).map_or(&[], Vec::as_slice),
                    ..own
                };
                let mut shown = record.table.parts.iter();
                let shown = shown.find(|shown| shown.field == part.field);
                let mut ways = own.ways();
                ways.insert(
                    0,
                    Lead {
                        key: OWNER.to_owned(),
                        labels: None,
                        column: part.owner.to_owned(),
                        to: object.table,
                    },
                );
                places.push(Place {
                    target: properties.target,
                    table: part.table,
                    owner: Some((part.owner, object.table)),
                    single: shown
                        .is_some_and(|shown| matches!(shown.look, PartLook::Specialization(_))),
                    names: shown.map_or(part.names, |shown| shown.look.names()).into(),
                    about: properties.target,
                    operands: own.operands(shown.map_or(&[], |shown| shown.fields)),
                    ways,
                    columns: part.columns,
                });
            }
        }
        Ok(Self {
            records,
            fields,
            places,
        })
    }

    /// Those that the tenant added there.
    pub fn fields_of(&self, target: &str) -> &[Field] {
        self.fields.get(target).map_or(&[], Vec::as_slice)
    }

    pub fn place(&self, target: &str) -> Option<&Place> {
        self.places.iter().find(|place| place.target == target)
    }

    /// Where a link of this place leads.
    pub fn there(&self, way: &Lead) -> Option<&Place> {
        self.places.iter().find(|place| place.table == way.to)
    }

    /// The rows that lead to those of a place, and their link that does.
    pub fn leading(&self, place: &Place) -> Vec<(&Place, &Lead)> {
        if place.arrival().is_none() {
            return Vec::new();
        }
        let home = place.home();
        let all = self.places.iter().flat_map(|there| {
            let ways = there.ways.iter().filter(move |way| way.to == home);
            ways.filter(|way| way.key != OWNER || !there.single)
                .map(move |way| (there, way))
        });
        all.collect()
    }

    /// Those that a formula gathers.
    pub fn gathered(&self, place: &Place, related: &Related) -> Option<(&Place, &Lead)> {
        let mut all = self.leading(place).into_iter();
        all.find(|(there, way)| there.target == related.from && way.key == related.link)
    }

    /// What it reads of each of them.
    fn gathered_value(&self, place: &Place, related: &Related) -> Option<(&Place, &Operand)> {
        let (there, _) = self.gathered(place, related)?;
        let key = related.of.as_ref()?;
        let mut operands = there.operands.iter();
        let operand = operands.find(|one| one.key == *key && one.measured.is_none())?;
        Some((there, operand))
    }

    /// All that a formula reads, with the place that has it, and whether it is another record's.
    fn all_read(&self, place: &Place, pieces: &[Piece]) -> Vec<(bool, &Place, &Operand)> {
        let beyond = |link: Option<&str>| link.is_some_and(|link| link != OWNER);
        let reads = formula::reads(pieces).into_iter().filter_map(|read| {
            let (there, operand) = self.operand(place, &read)?;
            Some((beyond(read.link.as_deref()), there, operand))
        });
        let related = formula::related(pieces).and_then(|related| {
            let (there, operand) = self.gathered_value(place, related)?;
            Some((beyond(Some(&related.link)), there, operand))
        });
        reads.chain(related).collect()
    }

    /// What a formula reads, with the place that has it.
    pub fn operand(&self, place: &Place, read: &Read) -> Option<(&Place, &Operand)> {
        let place = match &read.link {
            None => self.place(place.target)?,
            Some(link) => self.there(place.ways.iter().find(|way| way.key == *link)?)?,
        };
        let mut operands = place.operands.iter();
        let operand = operands.find(|one| one.key == read.key)?;
        let is_there = read.link.is_none() || operand.measured.is_none();
        is_there.then_some((place, operand))
    }

    /// Those worked out there.
    fn calculated(&self, target: &str) -> impl Iterator<Item = (&Field, &[Piece])> {
        let fields = self.fields.get(target).into_iter().flatten();
        let active = fields.filter(|field| field.archived_at.is_none());
        active.filter_map(|field| Some((field, field.formula.as_deref()?)))
    }

    /// The tables where something is worked out.
    fn targets(&self) -> Vec<&'static str> {
        let places = self.places.iter().map(|place| place.target);
        let some = places.filter(|target| self.calculated(target).next().is_some());
        some.collect()
    }

    /// As if this field, new or not, was there as it is.
    pub fn with(&mut self, target: &str, field: Field) {
        let place = self.places.iter_mut().find(|place| place.target == target);
        if let Some(place) = place {
            let key = format!("{EXTENDED}{}", field.key);
            place.operands.retain(|one| one.key != key);
            place.operands.extend(operand(&field));
        }
        let fields = self.fields.entry(target.to_owned()).or_default();
        fields.retain(|one| one.id != field.id);
        fields.push(field);
    }
}

/// What a table has of its own, and what the tenant added there.
#[derive(Clone, Copy)]
struct Own<'a> {
    records: &'a [RecordType],
    record: &'a RecordType,
    table: &'static str,
    columns: &'static [Column],
    links: Links,
    fields: &'a [Field],
}

impl Own<'_> {
    fn operands(&self, shown: &[Shown]) -> Vec<Operand> {
        let own = shown.iter().filter_map(|shown| {
            let column = self.columns.iter().find(|column| column.key == shown.key)?;
            let mut lists = self.record.lists.iter();
            let is_list = lists.any(|(of, key, _)| (*of, *key) == (self.table, shown.key));
            let leads = self.links.iter().any(|(key, _)| *key == shown.key);
            let kind = match shown.kind {
                _ if is_list || leads => return None,
                FieldKind::Text | FieldKind::Url => Kind::Text,
                FieldKind::Number => Kind::Number,
                FieldKind::Boolean => Kind::YesNo,
                FieldKind::Date => Kind::Date,
                _ => return None,
            };
            Some(Operand {
                key: shown.key.to_owned(),
                labels: column.names.into(),
                kind,
                column: shown.key.to_owned(),
                field: None,
                measured: None,
            })
        });
        own.chain(self.fields.iter().filter_map(operand)).collect()
    }

    fn ways(&self) -> Vec<Lead> {
        let own = self.links.iter().filter_map(|(key, to)| {
            let column = self.columns.iter().find(|column| column.key == *key)?;
            let mut records = self.records.iter();
            let to = records.find(|record| record.object.name == *to)?;
            Some(Lead {
                key: (*key).to_owned(),
                labels: Some(column.names.into()),
                column: (*key).to_owned(),
                to: to.object.table,
            })
        });
        let added = self.fields.iter().filter_map(|field| {
            let active = field.archived_at.is_none() && !field.multiple;
            let target = field.target.as_deref().filter(|_| active)?;
            let to = self.records.iter().find(|record| {
                let properties = record.object.properties.as_ref();
                properties.is_some_and(|properties| properties.target == target)
            })?;
            Some(Lead {
                key: format!("{EXTENDED}{}", field.key),
                labels: Some(field.labels.clone()),
                column: field.column_name.clone()?,
                to: to.object.table,
            })
        });
        own.chain(added).collect()
    }
}

/// The value of an active field with a single one. Nothing for the others.
fn operand(field: &Field) -> Option<Operand> {
    if field.multiple || field.archived_at.is_some() {
        return None;
    }
    Some(Operand {
        key: format!("{EXTENDED}{}", field.key),
        labels: field.labels.clone(),
        kind: kind_of(field.field_type)?,
        column: field.column_name.clone()?,
        field: Some(field.clone()),
        measured: None,
    })
}

/// A time, in days, or yes or no. A step is none of what a formula reads: a guard tells it.
fn of_measure(one: Measure) -> Option<Operand> {
    let kind = match one.kind {
        measures::Kind::Duration => Kind::Number,
        measures::Kind::Flag => Kind::YesNo,
        measures::Kind::Step(_) => return None,
        // A new file or new levels move the zones without a word: what was worked out would
        // not follow.
        measures::Kind::Text | measures::Kind::Number => return None,
    };
    if one.key.starts_with(measures::ZONE) {
        return None;
    }
    let named = |language| {
        let any = || one.labels.iter().next().map(|(_, name)| name);
        let name = one.labels.get(language).or_else(any).unwrap_or_default();
        match kind {
            Kind::Number => format!("{name} ({})", measures::DAYS.get(language)),
            _ => name.to_owned(),
        }
    };
    Some(Operand {
        labels: Labels::in_each(named),
        key: one.key,
        kind,
        column: String::new(),
        field: None,
        measured: Some(one.sql),
    })
}

/// None for what cannot be worked out, nor read.
pub fn kind_of(field_type: FieldType) -> Option<Kind> {
    match field_type {
        FieldType::Text => Some(Kind::Text),
        FieldType::Number => Some(Kind::Number),
        FieldType::Boolean => Some(Kind::YesNo),
        FieldType::Date => Some(Kind::Date),
        _ => None,
    }
}

/// What a formula finds around it, in SQL.
struct Sheet<'a> {
    book: &'a Book,
    place: &'a Place,
    /// How the query calls the row.
    row: String,
    guards: HashMap<&'a str, String>,
    /// That of the records that lead here, which the query calls `g`.
    gathered: Option<String>,
}

/// The rows that a formula gathers, called `g`, for one of its own. `guard` is in SQL.
pub fn rows_of(
    book: &Book,
    place: &Place,
    related: &Related,
    guard: Option<&str>,
    row: &str,
) -> Option<String> {
    let (there, way) = book.gathered(place, related)?;
    let arrival = place.arrival()?;
    // What is archived counts no more, nor what belongs to it.
    let open = match there.owner {
        None => " AND g.archived_at IS NULL".to_owned(),
        Some(_) if way.key == OWNER => String::new(),
        Some((column, table)) => format!(
            " AND EXISTS (SELECT FROM {table} o WHERE o.id = g.\"{column}\"
                          AND o.archived_at IS NULL)"
        ),
    };
    let guard = guard.map_or(String::new(), |sql| format!(" AND COALESCE({sql}, false)"));
    Some(format!(
        "{} g WHERE g.\"{}\" = {row}.\"{arrival}\"{open}{guard}",
        there.table, way.column
    ))
}

/// The value of a field, in SQL.
fn value_of(operand: &Operand, row: &str) -> String {
    let sql = format!("{row}.\"{}\"", operand.column);
    match (operand.field.is_some(), operand.kind) {
        (false, Kind::Number) => format!("{sql}::numeric"),
        (false, Kind::Date) => format!("{sql}::date"),
        (false, Kind::Text) => format!("{sql}::text"),
        _ => sql,
    }
}

impl Around for Sheet<'_> {
    fn field(&self, read: &Read) -> Option<(Kind, String)> {
        let (there, operand) = self.book.operand(self.place, read)?;
        if let Some(sql) = &operand.measured {
            let sql = measures::of(sql, &format!("{}.id", self.row));
            return Some((operand.kind, format!("({sql})")));
        }
        let value = |row: &str| value_of(operand, row);
        let sql = match &read.link {
            None => value(&self.row),
            Some(link) => {
                let way = self.place.ways.iter().find(|way| way.key == *link)?;
                format!(
                    "(SELECT {} FROM {} l WHERE l.id = {}.\"{}\")",
                    value("l"),
                    there.table,
                    self.row,
                    way.column
                )
            }
        };
        Some((operand.kind, sql))
    }

    fn guard(&self, key: &str) -> Option<String> {
        self.guards
            .get(key)
            .map(|sql| format!("COALESCE({sql}, false)"))
    }

    fn related(&self, related: &Related) -> Option<Rows> {
        let guard = self.gathered.as_deref();
        let value = self.book.gathered_value(self.place, related);
        Some(Rows {
            from: rows_of(self.book, self.place, related, guard, &self.row)?,
            value: value.map(|(_, operand)| (operand.kind, value_of(operand, "g"))),
        })
    }
}

/// What the rows of a place read somewhere else.
#[derive(Clone, Debug)]
struct Elsewhere {
    /// Full name of the table.
    table: String,
    way: Route,
    /// The columns that count. None for any of them.
    columns: Option<Vec<String>>,
    /// When it is not the rows of the place that read it, but those that they gather.
    through: Option<Through>,
}

/// Rows that lead to those of a place.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Through {
    /// Full name of their table.
    table: String,
    /// Their column that leads there.
    column: String,
}

/// As [`Way`], through the columns of the tenant too.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Route {
    Column(String),
    Back(String),
    /// This column of the others has the record which they lead to: see [`Place::arrival`].
    Lead(String),
    Table {
        name: String,
        from: String,
        to: String,
    },
}

/// How to work out the fields of a table.
pub struct Plan {
    target: &'static str,
    table: &'static str,
    owner: Option<(&'static str, &'static str)>,
    /// The column and the SQL of each one, in order: each one reads the row that the one before
    /// gives, `r0` at first.
    steps: Vec<(String, String)>,
    /// From `$2` on.
    inputs: Vec<Json<Value>>,
    /// The results change with the day.
    daily: bool,
    /// Values of lists can be inside others, for the guards.
    with_lists: bool,
    elsewhere: Vec<Elsewhere>,
    /// The column that has the record which others lead to: see [`Place::arrival`].
    arrival: Option<&'static str>,
}

/// What it takes to try a formula on rows called `r0`. All of it is SQL, and the values of the
/// fields and the records that links lead to are arrays, in the order of what it reads.
pub struct Trial {
    pub reads: Vec<Read>,
    pub result: String,
    pub values: String,
    pub links: String,
    /// From `$2` on.
    pub inputs: Vec<Json<Value>>,
    pub known_inputs: String,
}

/// The first parameter of a plan: the one before has the rows.
const FIRST_INPUT: usize = 2;

/// A guard as a formula uses it: the same for everyone.
pub async fn guard(
    tx: &mut TenantTx,
    place: &Place,
    key: &str,
    row: &str,
    parameter: usize,
) -> Result<Condition> {
    let asked = Asked {
        key,
        object: place.about,
        row,
        parameter,
        draft: None,
    };
    let found = conditions::for_everyone(tx, asked).await?;
    match found.is_about_person {
        true => Err(Error::conflict(Reason::FormulaGuardPersonal)),
        false => Ok(found),
    }
}

/// Says where a guard of a formula is.
fn in_guard(error: Error, path: &str) -> Error {
    match error {
        Error::Internal(_) => error,
        error => error.on(format!("{path}.guard")),
    }
}

impl Plan {
    /// The one of this table. None if nothing is worked out there.
    pub async fn of(tx: &mut TenantTx, book: &Book, target: &str) -> Result<Option<Self>> {
        let fields: Vec<_> = book.calculated(target).collect();
        let (Some(place), false) = (book.place(target), fields.is_empty()) else {
            return Ok(None);
        };
        // What each one needs in the same row comes before.
        let mut needs: Vec<HashSet<String>> = Vec::new();
        for (_, pieces) in &fields {
            needs.push(own_needs(tx, book, place, pieces).await?);
        }
        let mut left: Vec<usize> = (0..fields.len()).collect();
        let mut order = Vec::new();
        while !left.is_empty() {
            let waits = |one: usize| {
                let mut others = left.iter();
                others.any(|other| needs[one].contains(&fields[*other].0.key))
            };
            let Some(next) = left.iter().position(|one| !waits(*one)) else {
                let path = left
                    .iter()
                    .map(|one| fields[*one].0.labels.clone())
                    .collect();
                return Err(Error::conflict(Reason::FormulaLoop { path }));
            };
            order.push(left.remove(next));
        }
        let mut plan = Self::empty(place);
        for one in order {
            let (field, pieces) = fields[one];
            let (kind, sql) = plan.add(tx, book, place, pieces, "formula").await?;
            check_kind(field.field_type, kind)?;
            let Some(column) = &field.column_name else {
                continue;
            };
            plan.steps.push((column.clone(), sql));
        }
        Ok(Some(plan))
    }

    fn empty(place: &Place) -> Self {
        Self {
            target: place.target,
            table: place.table,
            owner: place.owner,
            steps: Vec::new(),
            inputs: Vec::new(),
            daily: false,
            with_lists: false,
            elsewhere: Vec::new(),
            arrival: place.arrival().filter(|column| *column != "id"),
        }
    }

    /// What a formula gives for the row of the last step.
    async fn add(
        &mut self,
        tx: &mut TenantTx,
        book: &Book,
        place: &Place,
        pieces: &[Piece],
        path: &str,
    ) -> Result<(Kind, String)> {
        let row = format!("r{}", self.steps.len());
        let mut found = HashMap::new();
        for key in formula::guards(pieces) {
            let parameter = FIRST_INPUT + self.inputs.len();
            let guard = guard(tx, place, key, &row, parameter).await;
            let guard = guard.map_err(|error| in_guard(error, path))?;
            self.inputs.push(guard.input);
            self.daily = true;
            self.with_lists = true;
            for read in guard.reads {
                self.reads(Elsewhere {
                    table: read.table,
                    way: read.way.into(),
                    columns: None,
                    through: None,
                });
            }
            found.insert(key, guard.sql);
        }
        let gathered = match formula::related(pieces) {
            Some(related) => self.gathers(tx, book, place, related, path).await?,
            None => None,
        };
        self.daily |= formula::is_daily(pieces);
        for read in formula::reads(pieces) {
            let Some(link) = &read.link else {
                if Measure::is_one(&read.key) {
                    self.daily = true;
                    self.reads(Elsewhere {
                        table: measures::TABLE.to_owned(),
                        way: Route::Back(measures::RECORD.to_owned()),
                        columns: None,
                        through: None,
                    });
                }
                continue;
            };
            let way = place.ways.iter().find(|way| way.key == *link);
            if let (Some(way), Some((_, operand))) = (way, book.operand(place, &read)) {
                self.reads(Elsewhere {
                    table: way.to.to_owned(),
                    way: Route::Column(way.column.clone()),
                    columns: Some(vec![operand.column.clone()]),
                    through: None,
                });
            }
        }
        let sheet = Sheet {
            book,
            place,
            row,
            guards: found,
            gathered,
        };
        formula::compile(pieces, path, &sheet)
    }

    /// What it takes to follow the records that lead here. Returns the SQL of their guard.
    async fn gathers(
        &mut self,
        tx: &mut TenantTx,
        book: &Book,
        place: &Place,
        related: &Related,
        path: &str,
    ) -> Result<Option<String>> {
        // It is told with the rest of what does not hold.
        let Some((there, way)) = book.gathered(place, related) else {
            return Ok(None);
        };
        self.reads(Elsewhere {
            table: there.table.to_owned(),
            way: Route::Lead(way.column.clone()),
            columns: None,
            through: None,
        });
        let through = Through {
            table: there.table.to_owned(),
            column: way.column.clone(),
        };
        if let Some((column, table)) = there.owner.filter(|_| way.key != OWNER) {
            self.reads(Elsewhere {
                table: table.to_owned(),
                way: Route::Column(column.to_owned()),
                columns: Some(vec!["archived_at".to_owned()]),
                through: Some(through.clone()),
            });
        }
        let Some(key) = &related.guard else {
            return Ok(None);
        };
        let parameter = FIRST_INPUT + self.inputs.len();
        let found = guard(tx, there, key, "g", parameter).await;
        let found = found.map_err(|error| in_guard(error, &format!("{path}[0]")))?;
        self.inputs.push(found.input);
        self.daily = true;
        self.with_lists = true;
        for read in found.reads {
            self.reads(Elsewhere {
                table: read.table,
                way: read.way.into(),
                columns: None,
                through: Some(through.clone()),
            });
        }
        Ok(Some(found.sql))
    }

    fn reads(&mut self, one: Elsewhere) {
        let same = |known: &&mut Elsewhere| {
            (&known.table, &known.way, &known.through) == (&one.table, &one.way, &one.through)
        };
        let same = self.elsewhere.iter_mut().find(same);
        let Some(same) = same else {
            self.elsewhere.push(one);
            return;
        };
        match (&mut same.columns, one.columns) {
            (Some(known), Some(new)) => {
                known.extend(new);
                known.sort_unstable();
                known.dedup();
            }
            (columns, _) => *columns = None,
        }
    }

    /// Of all that gives the results, but for the day and the lists.
    fn signature(&self) -> Result<String> {
        let inputs = serde_json::to_string(&self.inputs)?;
        let mut all = Sha256::new();
        all.update(format!("{:?} {inputs}", self.steps));
        let mut text = String::new();
        for byte in all.finalize() {
            let _ = write!(text, "{byte:02x}");
        }
        Ok(text)
    }

    pub async fn trial(
        tx: &mut TenantTx,
        book: &Book,
        place: &Place,
        pieces: &[Piece],
    ) -> Result<(Kind, Trial)> {
        let mut plan = Self::empty(place);
        let (kind, sql) = plan.add(tx, book, place, pieces, "formula").await?;
        let sheet = Sheet {
            book,
            place,
            row: "r0".to_owned(),
            guards: HashMap::new(),
            gathered: None,
        };
        let reads = formula::reads(pieces);
        let values = reads.iter().filter_map(|read| Some(sheet.field(read)?.1));
        let values: Vec<_> = values.collect();
        let links = reads.iter().map(|read| {
            let way = place
                .ways
                .iter()
                .find(|way| Some(&way.key) == read.link.as_ref());
            way.map_or("NULL".to_owned(), |way| format!("r0.\"{}\"", way.column))
        });
        let links: Vec<_> = links.collect();
        let known_inputs = plan.known_inputs();
        Ok((
            kind,
            Trial {
                result: sql,
                values: format!("jsonb_build_array({})", values.join(", ")),
                links: format!("jsonb_build_array({})", links.join(", ")),
                inputs: plan.inputs,
                known_inputs,
                reads,
            },
        ))
    }

    /// A row that is not saved, with what is worked out. None if one of its values is not of
    /// the type of its column.
    pub async fn of_draft(&self, tx: &mut TenantTx, row: &Value) -> Result<Option<Value>> {
        let base = format!("jsonb_populate_record(NULL::{}, $1::jsonb) r0", self.table);
        let (from, last) = self.worked_out(&base);
        let query = format!(
            "SELECT to_jsonb({last}) FROM {from} WHERE true{}",
            self.known_inputs()
        );
        let mut query = sqlx::query_scalar(AssertSqlSafe(query)).bind(row);
        for input in &self.inputs {
            query = query.bind(input);
        }
        match query.fetch_one(tx.conn()).await {
            Ok(found) => Ok(Some(found)),
            Err(sqlx::Error::Database(error))
                if error.code().is_some_and(|code| code.starts_with("22")) =>
            {
                Ok(None)
            }
            Err(error) => Err(error.into()),
        }
    }

    /// The rows of `base`, that are of the type of the table and called `r0`, each with what is
    /// worked out. Returns what follows FROM, and the name of the last row.
    fn worked_out(&self, base: &str) -> (String, String) {
        let mut from = base.to_owned();
        for (rank, (column, sql)) in self.steps.iter().enumerate() {
            let _ = write!(
                from,
                "\nCROSS JOIN LATERAL jsonb_populate_record(r{rank},
                     jsonb_build_object('{column}', {sql})) r{}",
                rank + 1
            );
        }
        (from, format!("r{}", self.steps.len()))
    }

    /// For the database to know the type of every parameter.
    fn known_inputs(&self) -> String {
        let all = (FIRST_INPUT..).take(self.inputs.len());
        all.map(|rank| format!(" AND (${rank}::jsonb IS NULL OR true)"))
            .collect()
    }

    fn changeable(&self, row: &str) -> String {
        changeable(self.owner, row)
    }

    /// Works out these rows. Only what is different is written, in the columns alone: the
    /// version of a record stays, since nobody changed it. Returns those that were different.
    pub async fn settle(&self, tx: &mut TenantTx, ids: &[Uuid]) -> Result<Vec<Uuid>> {
        // Someone who is changing what it reads ends first.
        sqlx::query(AssertSqlSafe(format!(
            "SELECT FROM (SELECT id FROM {} WHERE id = ANY ($1) ORDER BY id FOR NO KEY UPDATE) t",
            self.table
        )))
        .bind(ids)
        .execute(tx.conn())
        .await?;
        let (from, last) = self.worked_out(&format!("{} r0", self.table));
        let columns: Vec<&str> = self
            .steps
            .iter()
            .map(|(column, _)| column.as_str())
            .collect();
        let each = |before: &str, between: &str| {
            let all = columns.iter().map(|column| format!("{before}\"{column}\""));
            all.collect::<Vec<_>>().join(between)
        };
        let set: Vec<_> = (columns.iter())
            .map(|column| format!("\"{column}\" = c.\"{column}\""))
            .collect();
        let query = format!(
            "UPDATE {} t SET {} FROM (
                 SELECT r0.id, {} FROM {from}
                 WHERE r0.id = ANY ($1) AND {}{}
             ) c WHERE t.id = c.id AND ROW({}) IS DISTINCT FROM ROW({})
             RETURNING t.id",
            self.table,
            set.join(", "),
            each(&format!("{last}."), ", "),
            self.changeable("r0"),
            self.known_inputs(),
            each("t.", ", "),
            each("c.", ", "),
        );
        let mut query = sqlx::query_scalar(AssertSqlSafe(query)).bind(ids);
        for input in &self.inputs {
            query = query.bind(input);
        }
        Ok(query.fetch_all(tx.conn()).await?)
    }

    /// How many values that are there would be replaced by another one, or emptied.
    async fn replaced(&self, tx: &mut TenantTx, column: &str) -> Result<i64> {
        let (from, last) = self.worked_out(&format!("{} r0", self.table));
        let query = format!(
            "SELECT count(*) FROM {from}
             WHERE $1::uuid[] IS NULL AND r0.\"{column}\" IS NOT NULL
                 AND r0.\"{column}\" IS DISTINCT FROM {last}.\"{column}\" AND {}{}",
            self.changeable("r0"),
            self.known_inputs(),
        );
        let mut query = sqlx::query_scalar(AssertSqlSafe(query)).bind(None::<Vec<Uuid>>);
        for input in &self.inputs {
            query = query.bind(input);
        }
        Ok(query.fetch_one(tx.conn()).await?)
    }
}

impl From<Way> for Route {
    fn from(way: Way) -> Self {
        match way {
            Way::Column(column) => Self::Column(column.to_owned()),
            Way::Back(column) => Self::Back(column.to_owned()),
            Way::Table { name, from, to } => Self::Table {
                name: name.to_owned(),
                from: from.to_owned(),
                to: to.to_owned(),
            },
        }
    }
}

pub fn check_kind(field_type: FieldType, found: Kind) -> Result<()> {
    match kind_of(field_type) {
        Some(expected) if expected != found => {
            Err(Error::invalid(Reason::FormulaResult { expected, found }).on("formula"))
        }
        _ => Ok(()),
    }
}

/// Keys of the properties of its own row that a formula looks at.
async fn own_needs(
    tx: &mut TenantTx,
    book: &Book,
    place: &Place,
    pieces: &[Piece],
) -> Result<HashSet<String>> {
    let needs = needs(tx, book, place, pieces).await?.into_iter();
    let own = needs.filter(|(table, _)| *table == place.table);
    Ok(own.map(|(_, key)| key).collect())
}

/// The properties that a formula looks at in rows that are, or lead to, those of a table: the
/// full name of their table, and their key. Those of its guards too.
async fn needs(
    tx: &mut TenantTx,
    book: &Book,
    place: &Place,
    pieces: &[Piece],
) -> Result<Vec<(&'static str, String)>> {
    let mut all = Vec::new();
    for read in formula::reads(pieces) {
        let way = read.link.as_ref();
        let table = match way {
            None => Some(place.table),
            Some(link) => {
                let mut ways = place.ways.iter();
                ways.find(|way| way.key == *link).map(|way| way.to)
            }
        };
        if let (Some(table), Some(key)) = (table, read.key.strip_prefix(EXTENDED)) {
            all.push((table, key.to_owned()));
        }
    }
    let guards = formula::guards(pieces).into_iter();
    let mut guards: Vec<_> = guards.map(|key| (place, key)).collect();
    let related = formula::related(pieces);
    if let Some((related, (there, _))) =
        related.and_then(|related| Some((related, book.gathered(place, related)?)))
    {
        let of = related
            .of
            .as_deref()
            .and_then(|of| of.strip_prefix(EXTENDED));
        all.extend(of.map(|key| (there.table, key.to_owned())));
        guards.extend(related.guard.as_deref().map(|key| (there, key)));
    }
    for (about, key) in guards {
        let guard = guard(tx, about, key, "r0", FIRST_INPUT).await;
        let guard = guard.map_err(|error| in_guard(error, "formula"))?;
        let records = tx.records().await?;
        for (target, key) in guard.properties {
            if let Some(table) = links::table_of(&records, target) {
                all.push((table, key));
            }
        }
    }
    Ok(all)
}

/// Refuses a formula that needs its own result, even through others, and tells the way.
pub async fn check_loops(tx: &mut TenantTx, book: &Book) -> Result<()> {
    type Node = (&'static str, String);
    let mut graph: BTreeMap<Node, (Labels, Vec<Node>)> = BTreeMap::new();
    for target in book.targets() {
        let Some(place) = book.place(target) else {
            continue;
        };
        for (field, pieces) in book.calculated(target) {
            let needs = needs(tx, book, place, pieces).await?;
            graph.insert(
                (place.table, field.key.clone()),
                (field.labels.clone(), needs),
            );
        }
    }
    // Those that need nothing else go, until only loops and what leads to them are left.
    let mut chain = 0;
    loop {
        let free =
            |(_, needs): &(Labels, Vec<Node>)| !needs.iter().any(|one| graph.contains_key(one));
        let free: Vec<Node> = (graph.iter())
            .filter(|(_, one)| free(one))
            .map(|(node, _)| node.clone())
            .collect();
        if free.is_empty() {
            break;
        }
        chain += 1;
        graph.retain(|node, _| !free.contains(node));
    }
    let Some(first) = graph.keys().next().cloned() else {
        return match chain > MAX_CHAIN {
            true => Err(Error::invalid(Reason::FormulaChain { max: MAX_CHAIN }).on("formula")),
            false => Ok(()),
        };
    };
    // From one to what it needs, a loop is always met.
    let mut way = vec![first];
    loop {
        let (_, needs) = &graph[&way[way.len() - 1]];
        let Some(next) = needs.iter().find(|one| graph.contains_key(*one)) else {
            return Ok(());
        };
        if let Some(start) = way.iter().position(|one| one == next) {
            let round = way[start..].iter().chain([next]);
            let path = round.map(|one| graph[one].0.clone()).collect();
            return Err(Error::invalid(Reason::FormulaLoop { path }).on("formula"));
        }
        way.push(next.clone());
    }
}

/// Whether a formula tells who someone is: it reads something that does.
pub fn is_personal(book: &Book, personal: &Personal, target: &str, pieces: &[Piece]) -> bool {
    let Some(place) = book.place(target) else {
        return false;
    };
    let mut found = book.all_read(place, pieces).into_iter();
    found.any(|(_, there, operand)| tells(personal, there, operand))
}

/// Whether a value tells who someone is.
pub fn tells(personal: &Personal, there: &Place, operand: &Operand) -> bool {
    match &operand.field {
        Some(field) => personal.has_added(field.id),
        None => personal.has(there.table, &operand.key),
    }
}

/// What someone is does not leave their record: nobody would find it there to erase it.
pub fn check_personal(
    book: &Book,
    personal: &Personal,
    target: &str,
    pieces: &[Piece],
) -> Result<()> {
    let Some(place) = book.place(target) else {
        return Ok(());
    };
    for (beyond, there, operand) in book.all_read(place, pieces) {
        if beyond && tells(personal, there, operand) {
            let field = operand.labels.clone();
            return Err(Error::invalid(Reason::FormulaPersonal { field }).on("formula"));
        }
    }
    Ok(())
}

/// Works out the fields of these rows, that were just written.
pub async fn settle(tx: &mut TenantTx, target: &str, ids: &[Uuid]) -> Result<()> {
    let book = Book::read(tx).await?;
    // Nobody is kept from working by a formula that no longer holds: it is told in the settings.
    match Plan::of(tx, &book, target).await {
        Ok(Some(plan)) => drop(plan.settle(tx, ids).await?),
        Ok(None) => {}
        Err(error) => broken(target, error)?,
    }
    Ok(())
}

/// Passes on a failure, and only notes what is refused.
fn broken(target: &str, error: Error) -> Result<()> {
    if error.reason().is_none() {
        return Err(error);
    }
    tracing::warn!(
        target,
        ?error,
        "the calculated fields of a table no longer hold"
    );
    Ok(())
}

/// What is made by the program itself can be the same twice, without stopping anyone.
async fn allow_twins(tx: &mut TenantTx, allowed: bool) -> Result<()> {
    sqlx::query("SELECT set_config('app.made_up', $1, true)")
        .bind(if allowed { "on" } else { "" })
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// At the end of every operation: see [`crm_kernel::Module::settle`].
pub async fn after(tx: &mut TenantTx) -> Result<()> {
    let any: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM schemas.fields WHERE formula IS NOT NULL)
             OR EXISTS (SELECT FROM schemas.computed)",
    )
    .fetch_one(tx.conn())
    .await?;
    if !any {
        return Ok(());
    }
    let book = Book::read(tx).await?;
    if tx.changes_settings().await? {
        check(tx, &book).await?;
        sqlx::query("UPDATE schemas.calculation SET checked = false WHERE checked")
            .execute(tx.conn())
            .await?;
    }
    let changed: HashSet<String> = sqlx::query_scalar(
        "SELECT DISTINCT table_name FROM kernel.tracking
         WHERE operation_id = kernel.current_operation()",
    )
    .fetch_all(tx.conn())
    .await?
    .into_iter()
    .collect();
    let mut plans = Vec::new();
    for target in book.targets() {
        plans.extend(plan_of(tx, &book, target).await?);
    }
    for plan in &plans {
        if changed.contains(plan.table) {
            let ids: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(format!(
                "SELECT c.id FROM schemas.changed_rows($1, NULL) c (id)
                     JOIN {} t ON t.id = c.id",
                plan.table
            )))
            .bind(plan.table)
            .fetch_all(tx.conn())
            .await?;
            allow_twins(tx, true).await?;
            plan.settle(tx, &ids).await?;
            allow_twins(tx, false).await?;
            if !plan.elsewhere.is_empty() {
                // What it read may be changing at the same time.
                wait_for(tx, plan.target, None, "SELECT unnest($3::uuid[])", &ids).await?;
            }
        }
    }
    // Once all of them are right: one can read what another one just gave.
    for plan in &plans {
        for read in &plan.elsewhere {
            plan.note(tx, &changed, read).await?;
        }
    }
    Ok(())
}

/// Has these rows worked out soon. `found` gives the ids, maybe from the third parameter.
///
/// What comes of the last event of this transaction follows it, and is told in its turn. Nothing
/// is told of what the settings alone change.
async fn wait_for(
    tx: &mut TenantTx,
    target: &str,
    column: Option<&str>,
    found: &str,
    ids: &[Uuid],
) -> Result<()> {
    sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO schemas.to_compute (target, column_name, record_id, cause_id)
         SELECT $1, $2, f.id, COALESCE(
             (SELECT uid FROM kernel.events WHERE operation_id = kernel.current_operation()
              ORDER BY id DESC LIMIT 1), kernel.current_cause())
         FROM ({found}) f (id) WHERE $3::uuid[] IS NOT NULL"
    )))
    .bind(target)
    .bind(column)
    .bind(ids)
    .execute(tx.conn())
    .await?;
    Ok(())
}

impl Plan {
    /// Has the rows that read what just changed there worked out soon.
    async fn note(
        &self,
        tx: &mut TenantTx,
        changed: &HashSet<String>,
        read: &Elsewhere,
    ) -> Result<()> {
        for (column, found) in read.found(changed) {
            let Some(through) = &read.through else {
                // What leads to a record leads to what it has alone.
                let column = match read.way {
                    Route::Lead(_) => self.arrival,
                    _ => column,
                };
                wait_for(tx, self.target, column, &found, &[]).await?;
                continue;
            };
            let Through {
                table,
                column: lead,
            } = through;
            let column = column.unwrap_or("id");
            let found = format!(
                "SELECT DISTINCT \"{lead}\" FROM {table}
                 WHERE \"{column}\" IN ({found}) AND \"{lead}\" IS NOT NULL"
            );
            wait_for(tx, self.target, self.arrival, &found, &[]).await?;
        }
        Ok(())
    }
}

impl Plan {
    /// Tells that these rows have another result, each one with the event that it follows: a
    /// workflow can start, and other programs know. Their history does not have it.
    async fn tell(
        &self,
        tx: &mut TenantTx,
        book: &Book,
        changed: Vec<(Uuid, Option<Uuid>)>,
    ) -> Result<()> {
        let home = self.owner.map_or(self.table, |(_, table)| table);
        let mut records = book.records.iter();
        let record = records.find(|record| record.object.table == home);
        let event = record.and_then(|record| {
            let name = format!("{}.updated", record.object.name);
            let mut events = record.object.events.iter();
            events.find(|event| event.name() == name).copied()
        });
        let (Some(event), false) = (event, changed.is_empty()) else {
            return Ok(());
        };
        let mut told: BTreeMap<Uuid, Option<Uuid>> = BTreeMap::new();
        match self.owner {
            None => told.extend(changed),
            Some((column, _)) => {
                let causes: HashMap<Uuid, Option<Uuid>> = changed.into_iter().collect();
                let ids: Vec<Uuid> = causes.keys().copied().collect();
                let owners: Vec<(Uuid, Uuid)> = sqlx::query_as(AssertSqlSafe(format!(
                    "SELECT \"{column}\", id FROM {} WHERE id = ANY ($1)",
                    self.table
                )))
                .bind(ids)
                .fetch_all(tx.conn())
                .await?;
                let owners = owners.into_iter();
                told.extend(owners.map(|(owner, id)| (owner, causes.get(&id).copied().flatten())));
            }
        }
        tell_all(tx, event, &told).await
    }
}

async fn tell_all(
    tx: &mut TenantTx,
    event: EventType,
    told: &BTreeMap<Uuid, Option<Uuid>>,
) -> Result<()> {
    act_as(tx, ACTOR).await?;
    for (id, cause) in told {
        match cause {
            Some(cause) => events::follow(tx, *cause).await?,
            None => events::follow_nothing(tx).await?,
        }
        events::record(tx, event, *id).await?;
    }
    events::follow_nothing(tx).await?;
    act_as(tx, NOBODY).await
}

/// Nothing changes for someone who is anonymised. `owner`: for the rows of a record, the column
/// that has its id, and its table.
pub fn changeable(owner: Option<(&str, &str)>, row: &str) -> String {
    match owner {
        None => format!("to_jsonb({row}) ->> 'anonymised_at' IS NULL"),
        Some((column, table)) => format!(
            "NOT EXISTS (SELECT FROM {table} o WHERE o.id = {row}.\"{column}\"
                 AND to_jsonb(o) ->> 'anonymised_at' IS NOT NULL)"
        ),
    }
}

/// Nobody did it: it is neither told in the journal, nor kept from what is anonymised.
const NOBODY: &str = "migration";

async fn act_as(tx: &mut TenantTx, actor: &str) -> Result<()> {
    sqlx::query("SELECT set_config('app.actor', $1, true)")
        .bind(actor)
        .execute(tx.conn())
        .await?;
    Ok(())
}

impl Elsewhere {
    /// The queries that give which rows read what just changed there: the values of a column of
    /// theirs, or their ids without any.
    fn found(&self, changed: &HashSet<String>) -> Vec<(Option<&str>, String)> {
        // Names of tables and of columns only come from the code, or are in [a-z0-9_].
        let table = self.table.replace('"', "");
        let rows = || {
            let columns = self.columns.as_ref().map_or("NULL".to_owned(), |columns| {
                format!("ARRAY['{}']", columns.join("', '"))
            });
            format!("SELECT * FROM schemas.changed_rows('{table}', {columns})")
        };
        let owners = |table: &str, owner: &str| {
            format!("SELECT * FROM schemas.changed_owners('{table}', '{owner}')")
        };
        let has_changed = changed.contains(&table);
        let mut all = Vec::new();
        match &self.way {
            Route::Column(column) if has_changed => all.push((Some(column.as_str()), rows())),
            Route::Back(column) | Route::Lead(column) if has_changed => {
                all.push((None, owners(&table, column)))
            }
            Route::Table { name, from, to } => {
                if changed.contains(name) {
                    all.push((None, owners(name, from)));
                }
                if has_changed {
                    let rows = rows();
                    let others = format!(
                        "SELECT DISTINCT \"{from}\" FROM {name} WHERE \"{to}\" IN ({rows})"
                    );
                    all.push((None, others));
                }
            }
            _ => {}
        }
        all
    }
}

/// Checks the formula that a field is about to have. `field` is as it will be. Returns whether
/// it tells who someone is.
pub async fn check_field(tx: &mut TenantTx, target: &str, field: &Field) -> Result<bool> {
    let Some(pieces) = &field.formula else {
        return Ok(field.personal);
    };
    let mut book = Book::read(tx).await?;
    book.with(target, field.clone());
    // What it reads, before what it leads to.
    let found = try_one(tx, &book, target, pieces).await?;
    check_kind(field.field_type, found)?;
    check_loops(tx, &book).await?;
    let personal = Personal::read(tx).await?;
    check_personal(&book, &personal, target, pieces)?;
    Ok(field.personal || is_personal(&book, &personal, target, pieces))
}

/// How many values typed by hand would be replaced if this field was worked out. `field` is as
/// it will be.
pub async fn replaced(tx: &mut TenantTx, target: &str, field: &Field) -> Result<i64> {
    let mut book = Book::read(tx).await?;
    book.with(target, field.clone());
    let plan = Plan::of(tx, &book, target).await?;
    match (plan, &field.column_name) {
        (Some(plan), Some(column)) => plan.replaced(tx, column).await,
        _ => Ok(0),
    }
}

/// Refuses settings that a formula does not hold with. Those that read something personal are.
async fn check(tx: &mut TenantTx, book: &Book) -> Result<()> {
    check_loops(tx, book).await?;
    let personal = Personal::read(tx).await?;
    for target in book.targets() {
        for (field, pieces) in book.calculated(target) {
            let told = |error: Error| match error.reason() {
                None => error,
                Some(reason) => Error::conflict(Reason::FormulaBroken {
                    field: field.labels.clone(),
                    why: Value::Object(reason.clone()),
                }),
            };
            check_personal(book, &personal, target, pieces).map_err(told)?;
            if !field.personal && is_personal(book, &personal, target, pieces) {
                sqlx::query("UPDATE schemas.fields SET personal = true WHERE id = $1")
                    .bind(field.id)
                    .execute(tx.conn())
                    .await?;
            }
            try_one(tx, book, target, pieces).await.map_err(told)?;
        }
    }
    Ok(())
}

/// What a formula gives, if it holds.
pub async fn try_one(
    tx: &mut TenantTx,
    book: &Book,
    target: &str,
    pieces: &[Piece],
) -> Result<Kind> {
    let place = book.place(target).ok_or(Error::NotFound)?;
    let mut plan = Plan::empty(place);
    let (kind, _) = plan.add(tx, book, place, pieces, "formula").await?;
    Ok(kind)
}

/// Those whose formula no longer holds, among the settings.
pub async fn unsound(tx: &mut TenantTx) -> Result<Vec<Usage>> {
    let book = Book::read(tx).await?;
    let mut all = Vec::new();
    for target in book.targets() {
        for (field, pieces) in book.calculated(target) {
            match try_one(tx, &book, target, pieces).await {
                Ok(_) => {}
                Err(error) if error.reason().is_some() => all.push(usage(field)),
                Err(error) => return Err(error),
            }
        }
    }
    Ok(all)
}

fn usage(field: &Field) -> Usage {
    Usage {
        object: links::FIELD,
        id: field.id,
        labels: field.labels.clone(),
    }
}

/// The fields that are worked out with a setting: another field, a guard, a step.
pub async fn relying_on(tx: &mut TenantTx, setting: &Setting<'_>) -> Result<Vec<Usage>> {
    let kinds = [
        links::FIELD,
        GUARD,
        measures::OF_WORKFLOW,
        measures::OF_STEP,
    ];
    if !kinds.contains(&setting.kind) {
        return Ok(Vec::new());
    }
    let book = Book::read(tx).await?;
    let mut all = Vec::new();
    for target in book.targets() {
        let Some(place) = book.place(target) else {
            continue;
        };
        for (field, pieces) in book.calculated(target) {
            let uses = match setting.kind {
                GUARD => {
                    let gathered = formula::related(pieces).and_then(|one| one.guard.as_deref());
                    formula::guards(pieces).contains(&setting.key) || gathered == Some(setting.key)
                }
                measures::OF_WORKFLOW | measures::OF_STEP => {
                    let reads = formula::reads(pieces);
                    let mut reads = reads.iter();
                    reads.any(|read| measures::relies_on(&read.key, None, setting))
                }
                _ => {
                    let key = format!("{EXTENDED}{}", setting.key);
                    let of = |target: &str| target == setting.within;
                    let itself = of(target) && field.key == setting.key;
                    let gathered = formula::related(pieces).is_some_and(|related| {
                        let keys = [Some(&related.link), related.of.as_ref()];
                        of(&related.from) && keys.contains(&Some(&key))
                    });
                    gathered
                        || !itself
                            && formula::reads(pieces).iter().any(|read| {
                                let by = read.link.as_ref().is_some_and(|link| *link == key);
                                let there = book.operand(place, read);
                                let there = there.is_some_and(|(there, _)| of(there.target));
                                (by && of(target)) || (there && read.key == key)
                            })
                }
            };
            if uses {
                all.push(usage(field));
            }
        }
    }
    Ok(all)
}

/// Kind of a guard among the settings that others use.
const GUARD: &str = "guard";

/// Does a part of what waits. Returns whether there was anything.
pub async fn work(tx: &mut TenantTx) -> Result<bool> {
    let (waits, goes_on, unchecked): (bool, bool, bool) = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT EXISTS (SELECT FROM schemas.to_compute),
             EXISTS (SELECT FROM schemas.computed WHERE NOT done),
             (EXISTS (SELECT FROM schemas.fields WHERE formula IS NOT NULL)
                 OR EXISTS (SELECT FROM schemas.computed))
             AND NOT EXISTS (SELECT FROM schemas.calculation
                             WHERE checked AND day = {TODAY} AND applied = {APPLIED})"
    )))
    .fetch_one(tx.conn())
    .await?;
    if !waits && !goes_on && !unchecked {
        return Ok(false);
    }
    act_as(tx, NOBODY).await?;
    allow_twins(tx, true).await?;
    if unchecked {
        look(tx).await?;
        return Ok(true);
    }
    let book = Book::read(tx).await?;
    if waits && catch_up(tx, &book).await? {
        return Ok(true);
    }
    go_on(tx, &book).await
}

/// The last version of the settings that was applied from a file.
const APPLIED: &str =
    "COALESCE((SELECT max(id) FROM kernel.events WHERE kind = 'settings.applied'), 0)";

/// Looks for the tables that have to be worked out again.
async fn look(tx: &mut TenantTx) -> Result<()> {
    // What comes with a module was maybe written: nothing says for which tables.
    sqlx::query(AssertSqlSafe(format!(
        "UPDATE schemas.computed SET cursor = NULL, done = false, tells = false
         WHERE {APPLIED} > (SELECT applied FROM schemas.calculation)"
    )))
    .execute(tx.conn())
    .await?;
    // Before the settings are read: whatever changes meanwhile is looked at again.
    sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO schemas.calculation AS c (checked, day, applied)
         VALUES (true, {TODAY}, {APPLIED})
         ON CONFLICT (only_one) DO UPDATE
             SET checked = true, day = excluded.day, applied = excluded.applied"
    )))
    .execute(tx.conn())
    .await?;
    let today: String = sqlx::query_scalar(AssertSqlSafe(format!("SELECT {TODAY}::text")))
        .fetch_one(tx.conn())
        .await?;
    let lists: String = sqlx::query_scalar(
        "SELECT md5(COALESCE(string_agg(to_jsonb(v)::text, '' ORDER BY v.id), ''))
         FROM schemas.list_values v JOIN schemas.lists l ON l.key = v.list WHERE l.tree",
    )
    .fetch_one(tx.conn())
    .await?;
    let book = Book::read(tx).await?;
    let mut kept = Vec::new();
    for target in book.targets() {
        let plan = match Plan::of(tx, &book, target).await {
            Ok(Some(plan)) => plan,
            Ok(None) => continue,
            Err(error) => {
                broken(target, error)?;
                continue;
            }
        };
        let day = plan.daily.then_some(&today);
        let lists = plan.with_lists.then_some(&lists);
        let signature = format!("{} {day:?} {lists:?}", plan.signature()?);
        sqlx::query(
            "INSERT INTO schemas.computed AS c (target, signature) VALUES ($1, $2)
             ON CONFLICT (target) DO UPDATE
                 SET signature = excluded.signature, cursor = NULL, done = false,
                     tells = (c.done OR c.tells)
                         AND split_part(c.signature, ' ', 1) = split_part(excluded.signature, ' ', 1)
                 WHERE c.signature <> excluded.signature",
        )
        .bind(target)
        .bind(signature)
        .execute(tx.conn())
        .await?;
        kept.push(target);
    }
    sqlx::query("DELETE FROM schemas.computed WHERE target <> ALL ($1)")
        .bind(kept)
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// The plan of a table, or none if it no longer holds.
async fn plan_of(tx: &mut TenantTx, book: &Book, target: &str) -> Result<Option<Plan>> {
    match Plan::of(tx, book, target).await {
        Err(error) => broken(target, error).map(|()| None),
        plan => plan,
    }
}

/// Goes on with a table that has to be worked out again.
async fn go_on(tx: &mut TenantTx, book: &Book) -> Result<bool> {
    let next: Option<(String, Option<Uuid>, bool)> = sqlx::query_as(
        "SELECT target, cursor, tells FROM schemas.computed WHERE NOT done
         ORDER BY target LIMIT 1 FOR UPDATE SKIP LOCKED",
    )
    .fetch_optional(tx.conn())
    .await?;
    let Some((target, cursor, tells)) = next else {
        return Ok(false);
    };
    let ids = match plan_of(tx, book, &target).await? {
        None => Vec::new(),
        Some(plan) => {
            let ids = next_rows(tx, plan.table, None, cursor).await?;
            let changed = plan.settle(tx, &ids).await?;
            if tells {
                let changed = changed.into_iter().map(|id| (id, None));
                plan.tell(tx, book, changed.collect()).await?;
            }
            ids
        }
    };
    sqlx::query(
        "UPDATE schemas.computed SET cursor = COALESCE($2, cursor), done = $3 WHERE target = $1",
    )
    .bind(&target)
    .bind(ids.last())
    .bind(is_last(&ids))
    .execute(tx.conn())
    .await?;
    Ok(true)
}

/// The next ones, maybe only those whose column has this record.
async fn next_rows(
    tx: &mut TenantTx,
    table: &str,
    with: Option<(&str, Uuid)>,
    cursor: Option<Uuid>,
) -> Result<Vec<Uuid>> {
    let condition = with.map_or("$1::uuid IS NULL".to_owned(), |(column, _)| {
        format!("\"{column}\" = $1")
    });
    Ok(sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT id FROM {table} WHERE {condition} AND ($2::uuid IS NULL OR id > $2)
         ORDER BY id LIMIT {CHUNK}"
    )))
    .bind(with.map(|(_, record)| record))
    .bind(cursor)
    .fetch_all(tx.conn())
    .await?)
}

fn is_last(ids: &[Uuid]) -> bool {
    i64::try_from(ids.len()).is_ok_and(|count| count < CHUNK)
}

/// Works out some of the rows that read something that changed.
async fn catch_up(tx: &mut TenantTx, book: &Book) -> Result<bool> {
    let first: Option<(String, Option<String>, Uuid)> = sqlx::query_as(
        "SELECT target, column_name, record_id FROM schemas.to_compute
         ORDER BY id LIMIT 1 FOR UPDATE SKIP LOCKED",
    )
    .fetch_optional(tx.conn())
    .await?;
    let Some((target, column, record)) = first else {
        return Ok(false);
    };
    let plan = plan_of(tx, book, &target).await?;
    // They go first: whatever is added after that is done again.
    let Some(column) = column else {
        let waited: Vec<(Uuid, Option<Uuid>)> = sqlx::query_as(AssertSqlSafe(format!(
            "WITH gone AS (DELETE FROM schemas.to_compute WHERE id IN (
                 SELECT id FROM schemas.to_compute WHERE target = $1 AND column_name IS NULL
                 ORDER BY id LIMIT {CHUNK} FOR UPDATE SKIP LOCKED)
                 RETURNING id, record_id, cause_id)
             SELECT DISTINCT ON (record_id) record_id, cause_id FROM gone
             ORDER BY record_id, (cause_id IS NULL), id DESC"
        )))
        .bind(&target)
        .fetch_all(tx.conn())
        .await?;
        if let Some(plan) = plan {
            let causes: HashMap<Uuid, Option<Uuid>> = waited.into_iter().collect();
            let ids: Vec<Uuid> = causes.keys().copied().collect();
            let changed = plan.settle(tx, &ids).await?.into_iter();
            let changed = changed.filter_map(|id| Some((id, Some(causes.get(&id).copied()??))));
            plan.tell(tx, book, changed.collect()).await?;
        }
        return Ok(true);
    };
    let waited: Vec<(Option<Uuid>, Option<Uuid>)> = sqlx::query_as(
        "WITH gone AS (DELETE FROM schemas.to_compute WHERE id IN (
             SELECT id FROM schemas.to_compute
             WHERE target = $1 AND column_name = $2 AND record_id = $3 FOR UPDATE SKIP LOCKED)
             RETURNING id, cursor, cause_id)
         SELECT cursor, cause_id FROM gone ORDER BY id DESC",
    )
    .bind(&target)
    .bind(&column)
    .bind(record)
    .fetch_all(tx.conn())
    .await?;
    // The one that was least advanced. None is smaller than any.
    let cursor = waited.iter().map(|(cursor, _)| *cursor).min().flatten();
    let cause = waited.iter().find_map(|(_, cause)| *cause);
    let read = Route::Column(column.clone());
    let still = |plan: &Plan| {
        let mut elsewhere = plan.elsewhere.iter();
        plan.arrival == Some(&column)
            || elsewhere.any(|one| one.way == read && one.through.is_none())
    };
    let Some(plan) = plan.filter(still) else {
        return Ok(true);
    };
    let ids = next_rows(tx, plan.table, Some((&column, record)), cursor).await?;
    let changed = plan.settle(tx, &ids).await?;
    if cause.is_some() {
        let changed = changed.into_iter().map(|id| (id, cause)).collect();
        plan.tell(tx, book, changed).await?;
    }
    if !is_last(&ids) {
        sqlx::query(
            "INSERT INTO schemas.to_compute (target, column_name, record_id, cursor, cause_id)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(&target)
        .bind(&column)
        .bind(record)
        .bind(ids.last())
        .bind(cause)
        .execute(tx.conn())
        .await?;
    }
    Ok(true)
}
