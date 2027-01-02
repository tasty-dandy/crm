//! Making a formula on the screen: what it can read, what it gives for real records before
//! anything is saved, and the results while someone fills in a form.

use std::collections::{HashMap, HashSet};

use axum::Router;
use axum::extract::State;
use axum::routing::{get, post};
use crm_kernel::culture::Labels;
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::records::RecordType;
use crm_kernel::{Context, Db, Error, Permission, Result, TenantTx, conditions, masks};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use crate::calculated::{self, Book, OWNER, Place, Plan};
use crate::formula::{self, Kind, Piece, Read};
use crate::routes::Tables;
use crate::{FieldType, Personal, Table, WRITE, linked, links};

/// Records looked at to find some that tell something.
const LOOKED_AT: i64 = 200;
/// Those shown that have a result, and those that have none.
const SHOWN: usize = 4;
const WITHOUT: usize = 2;

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/formulas/{target}", get(choices))
        .route("/formulas/{target}/try", post(try_it))
        .route("/formulas/{target}/results", post(results))
}

/// What a formula can be made of.
#[derive(Serialize, TS)]
#[ts(export)]
struct FormulaChoices {
    fields: Vec<FormulaField>,
    /// Those that say the same for everyone.
    guards: Vec<FormulaGuard>,
    /// The records that lead there.
    related: Vec<FormulaSource>,
}

/// Records that lead to those that will have the result.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct FormulaSource {
    /// Their table.
    pub from: String,
    pub link: String,
    /// Several of them, as shown to people.
    pub labels: Labels,
    /// What their link is called. None for the rows of the record itself.
    pub through: Option<Labels>,
    pub fields: Vec<FormulaField>,
    pub guards: Vec<FormulaGuard>,
}

/// A field that a formula can read.
#[derive(Clone, Serialize, TS)]
#[ts(export)]
pub struct FormulaField {
    /// The link that leads to the record that has it. None for the record itself.
    link: Option<String>,
    pub key: String,
    pub labels: Labels,
    /// What the link is called. None for the record that a row belongs to.
    through: Option<Labels>,
    pub kind: Kind,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct FormulaGuard {
    pub key: String,
    pub labels: Labels,
}

#[derive(Deserialize)]
struct For {
    /// The one that will have the result: it does not read itself.
    field: Option<Uuid>,
}

async fn place_of<'a>(
    tx: &mut TenantTx,
    known: Tables,
    book: &'a Book,
    target: &str,
) -> Result<&'a Place> {
    let place = book.place(target).ok_or(Error::NotFound)?;
    let linked = linked::all(tx, known.0).await?;
    let mut linked = linked.iter().filter(|own| own.table.target == target);
    match linked.all(|own| own.is_seen(tx)) {
        true => Ok(place),
        false => Err(Error::NotFound),
    }
}

async fn choices(
    State(db): State<Db>,
    known: Tables,
    ctx: Context,
    Path(target): Path<String>,
    Query(For { field }): Query<For>,
) -> Result<Json<FormulaChoices>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let book = Book::read(&mut tx).await?;
    let place = place_of(&mut tx, known, &book, &target).await?;
    let personal = Personal::read(&mut tx).await?;
    let own = place.operands.iter();
    let own = own.filter(|one| field.is_none() || one.field.as_ref().map(|one| one.id) != field);
    let mut fields: Vec<_> = own.map(|one| told(None, None, one)).collect();
    for way in &place.ways {
        let Some(there) = book.there(way) else {
            continue;
        };
        for one in &there.operands {
            // What someone is does not leave their record.
            let is_told = way.key == OWNER || !calculated::tells(&personal, there, one);
            if is_told && one.measured.is_none() {
                fields.push(told(Some(way.key.clone()), way.labels.clone(), one));
            }
        }
    }
    let guards = guards_about(&mut tx, place).await?;
    let related = sources(&mut tx, known.0, &book, place, field).await?;
    Ok(Json(FormulaChoices {
        fields,
        guards,
        related,
    }))
}

/// The records that lead there, with what whoever asks can know of them. `field`: the one that
/// will have the result, if it is there.
pub async fn sources(
    tx: &mut TenantTx,
    known: &'static [Table],
    book: &Book,
    place: &Place,
    field: Option<Uuid>,
) -> Result<Vec<FormulaSource>> {
    let personal = Personal::read(tx).await?;
    let mut all = Vec::new();
    for (there, way) in book.leading(place) {
        match place_of(tx, axum::Extension(known), book, there.target).await {
            Ok(_) => {}
            // Nothing tells that it is there.
            Err(Error::NotFound) => continue,
            Err(error) => return Err(error),
        }
        let fields = there.operands.iter().filter(|one| {
            let itself = field.is_some() && one.field.as_ref().map(|one| one.id) == field;
            !itself
                && one.measured.is_none()
                && (way.key == OWNER || !calculated::tells(&personal, there, one))
        });
        all.push(FormulaSource {
            from: there.target.to_owned(),
            link: way.key.clone(),
            labels: there.names.clone(),
            through: way.labels.clone(),
            fields: fields.map(|one| told(None, None, one)).collect(),
            guards: guards_about(tx, there).await?,
        });
    }
    Ok(all)
}

/// The guards that a formula can ask there.
async fn guards_about(tx: &mut TenantTx, place: &Place) -> Result<Vec<FormulaGuard>> {
    let mut guards = Vec::new();
    for (key, labels) in conditions::about(tx, place.about).await? {
        let asked = conditions::Asked {
            key: &key,
            object: place.about,
            row: "r0",
            parameter: 2,
            draft: None,
        };
        match conditions::for_everyone(tx, asked).await {
            Ok(found) if !found.is_about_person => guards.push(FormulaGuard { key, labels }),
            Ok(_) => {}
            // One that no longer holds.
            Err(error) if error.reason().is_some() => {}
            Err(error) => return Err(error),
        }
    }
    Ok(guards)
}

fn told(
    link: Option<String>,
    through: Option<Labels>,
    operand: &calculated::Operand,
) -> FormulaField {
    FormulaField {
        link,
        key: operand.key.clone(),
        labels: operand.labels.clone(),
        through,
        kind: operand.kind,
    }
}

#[derive(Deserialize, TS)]
#[ts(export)]
#[serde(deny_unknown_fields)]
struct FormulaTrial {
    /// The field, if it is there already.
    #[serde(default)]
    field: Option<Uuid>,
    #[serde(rename = "type")]
    field_type: FieldType,
    formula: Vec<Piece>,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct FormulaTried {
    /// What it reads, in the order of the values.
    reads: Vec<FormulaField>,
    records: Vec<TriedRecord>,
    /// The masked fields that it reads: the result tells something of them.
    masked: Vec<Labels>,
    /// How many values typed by hand it would replace.
    #[ts(type = "number")]
    replaced: i64,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct TriedRecord {
    id: Uuid,
    name: String,
    values: Vec<TriedValue>,
    result: TriedValue,
    /// Ranks of the values without which there is no result.
    missing: Vec<usize>,
}

#[derive(Clone, Serialize, TS)]
#[serde(tag = "state", rename_all = "snake_case")]
#[ts(export)]
enum TriedValue {
    Shown {
        #[ts(type = "string | number | boolean | null")]
        value: Value,
    },
    /// Of a masked field.
    Masked,
    /// Of a record that whoever tries does not see.
    Hidden,
}

/// A row, its record, the result, the values, and the records that links lead to.
type Row = (Uuid, Uuid, Value, Value, Value);

async fn try_it(
    State(db): State<Db>,
    known: Tables,
    ctx: Context,
    Path(target): Path<String>,
    Json(asked): Json<FormulaTrial>,
) -> Result<Json<FormulaTried>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let mut book = Book::read(&mut tx).await?;
    place_of(&mut tx, known, &book, &target).await?;
    let now = match asked.field {
        None => None,
        Some(id) => {
            let all = crate::store::all_fields(&mut tx).await?;
            Some(
                all.into_iter()
                    .find(|one| one.id == id)
                    .ok_or(Error::NotFound)?,
            )
        }
    };
    let mut replaced = 0;
    if let Some(mut field) = now {
        let typed = !field.is_calculated() && field.field_type == asked.field_type;
        field.field_type = asked.field_type;
        field.formula = Some(asked.formula.clone());
        // Loops, and what is personal, are told before it is saved.
        calculated::check_field(&mut tx, &target, &field).await?;
        if typed {
            replaced = calculated::replaced(&mut tx, &target, &field).await?;
        }
        book.with(&target, field);
    } else {
        let personal = Personal::read(&mut tx).await?;
        calculated::check_personal(&book, &personal, &target, &asked.formula)?;
    }
    let place = book.place(&target).ok_or(Error::NotFound)?;
    let (kind, tried) = Plan::trial(&mut tx, &book, place, &asked.formula).await?;
    calculated::check_kind(asked.field_type, kind)?;

    let record = owner_of(&book, place)?;
    let mut rows: Vec<Row> = Vec::new();
    if tx.allows(record.table.read) {
        let (owners, in_charge) = match record.in_charge {
            Some(assignment) => (tx.owners_seen(assignment.read), assignment.column),
            None => (None, "id"),
        };
        let in_sight = crm_kernel::seen(record.object.table, in_charge, "o", 1);
        let on = match place.owner {
            None => "o.id = r0.id".to_owned(),
            Some((column, _)) => format!("o.id = r0.\"{column}\""),
        };
        let query = format!(
            "SELECT r0.id, o.id, COALESCE(to_jsonb({}), 'null'), {}, {}
             FROM {} r0 JOIN {} o ON {on}
             WHERE {in_sight} AND to_jsonb(r0) ->> 'archived_at' IS NULL
                 AND o.archived_at IS NULL{}
             ORDER BY r0.id DESC LIMIT {LOOKED_AT}",
            tried.result,
            tried.values,
            tried.links,
            place.table,
            record.object.table,
            tried.known_inputs,
        );
        let mut query = sqlx::query_as(AssertSqlSafe(query)).bind(owners);
        for input in &tried.inputs {
            query = query.bind(input);
        }
        rows = query.fetch_all(tx.conn()).await?;
    }
    let (with, without): (Vec<Row>, Vec<Row>) = rows
        .into_iter()
        .partition(|(_, _, result, ..)| !result.is_null());
    let with = with.into_iter().take(SHOWN);
    let rows: Vec<Row> = with.chain(without.into_iter().take(WITHOUT)).collect();
    let owners: Vec<Uuid> = rows.iter().map(|row| row.1).collect();
    let names = links::names(&mut tx, record, &owners).await?;
    let seen = seen_through(&mut tx, &book, place, &tried.reads, &rows).await?;

    let operands: Vec<_> = (tried.reads.iter())
        .filter_map(|read| Some((read, book.operand(place, read)?.1)))
        .collect();
    let is_masked =
        |one: &calculated::Operand| one.field.as_ref().is_some_and(|field| field.masked);
    let records = rows.into_iter().filter_map(|row| {
        let (id, owner, found, values, links) = row;
        let name = names.get(&owner)?.clone();
        let (mut all, mut missing) = (Vec::new(), Vec::new());
        for (rank, (read, operand)) in operands.iter().enumerate() {
            let value = values[rank].clone();
            let counts = found.is_null() && !formula::never_missing(&asked.formula, read);
            if value.is_null() && counts {
                missing.push(rank);
            }
            let there = links[rank].as_str().and_then(|id| id.parse().ok());
            let is_hidden = there.is_some_and(|there: Uuid| !seen.contains(&there));
            all.push(match is_hidden {
                true => TriedValue::Hidden,
                false if is_masked(operand) && !value.is_null() => TriedValue::Masked,
                false => TriedValue::Shown { value },
            });
        }
        // Otherwise it would tell what is not.
        let untold = all
            .iter()
            .find(|one| !matches!(one, TriedValue::Shown { .. }));
        let result = untold.cloned();
        Some(TriedRecord {
            id,
            name,
            result: result.unwrap_or(TriedValue::Shown { value: found }),
            values: all,
            missing,
        })
    });
    let records = records.collect();
    let masked = operands.iter().filter(|(_, one)| is_masked(one));
    let masked = masked.map(|(_, one)| one.labels.clone()).collect();
    let reads = operands.iter().map(|(read, one)| {
        let link = read.link.clone();
        let way = place
            .ways
            .iter()
            .find(|way| Some(&way.key) == link.as_ref());
        told(link, way.and_then(|way| way.labels.clone()), one)
    });
    Ok(Json(FormulaTried {
        reads: reads.collect(),
        records,
        masked,
        replaced,
    }))
}

/// The type of the records of a place, or of those that its rows belong to.
pub fn owner_of<'a>(book: &'a Book, place: &Place) -> Result<&'a RecordType> {
    let table = place.owner.map_or(place.table, |(_, table)| table);
    let mut records = book.records.iter();
    let record = records.find(|record| record.object.table == table);
    record.ok_or(Error::NotFound)
}

/// The records that links lead to, and that whoever asks sees.
async fn seen_through(
    tx: &mut TenantTx,
    book: &Book,
    place: &Place,
    reads: &[Read],
    rows: &[Row],
) -> Result<HashSet<Uuid>> {
    let mut asked: HashMap<&str, Vec<Uuid>> = HashMap::new();
    for (rank, read) in reads.iter().enumerate() {
        let way = place
            .ways
            .iter()
            .find(|way| Some(&way.key) == read.link.as_ref());
        let Some(way) = way else {
            continue;
        };
        let ids = rows
            .iter()
            .filter_map(|row| row.4[rank].as_str()?.parse::<Uuid>().ok());
        asked.entry(way.to).or_default().extend(ids);
    }
    let mut seen = HashSet::new();
    for (table, ids) in asked {
        if let Some(record) = book.records.iter().find(|one| one.object.table == table) {
            seen.extend(links::names(tx, record, &ids).await?.into_keys());
        }
    }
    Ok(seen)
}

/// What a form has for now.
#[derive(Deserialize, TS)]
#[ts(export)]
#[serde(deny_unknown_fields)]
struct FormulaDraft {
    /// The record or the row that is changed. None for a new one.
    #[serde(default)]
    id: Option<Uuid>,
    /// The record that a new row will belong to.
    #[serde(default)]
    record: Option<Uuid>,
    /// By key: `name`, or `extended.size`.
    #[ts(type = "Record<string, unknown>")]
    values: Map<String, Value>,
}

#[derive(Default, Serialize, TS)]
#[ts(export)]
struct FormulaResults {
    /// Of the calculated fields, by key. Nothing of those that cannot be told for now.
    #[ts(type = "Record<string, unknown>")]
    extended: Map<String, Value>,
}

/// What the calculated fields would be with what is typed. Saving works them out again.
async fn results(
    State(db): State<Db>,
    known: Tables,
    ctx: Context,
    Path(target): Path<String>,
    Json(draft): Json<FormulaDraft>,
) -> Result<Json<FormulaResults>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let book = Book::read(&mut tx).await?;
    let place = place_of(&mut tx, known, &book, &target).await?;
    let record = owner_of(&book, place)?;
    if !tx.allows(record.table.read) {
        return Err(Error::NotFound);
    }
    let plan = match Plan::of(&mut tx, &book, &target).await {
        Ok(Some(plan)) => plan,
        Ok(None) => return Ok(Json(FormulaResults::default())),
        // It is told in the settings.
        Err(error) if error.reason().is_some() => return Ok(Json(FormulaResults::default())),
        Err(error) => return Err(error),
    };
    let mut row = Map::new();
    if let Some(id) = draft.id {
        let now: Option<Value> = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT to_jsonb(t) FROM {} t WHERE id = $1",
            place.table
        )))
        .bind(id)
        .fetch_optional(tx.conn())
        .await?;
        if let Some(Value::Object(now)) = now {
            row = now;
        }
    }
    let owner = match place.owner {
        None => draft.id,
        Some((column, _)) => match row.get(column).and_then(Value::as_str) {
            Some(owner) => owner.parse().ok(),
            None => draft.record,
        },
    };
    if draft.id.is_some() && row.is_empty() {
        return Err(Error::NotFound);
    }
    if let Some(owner) = owner {
        if links::names(&mut tx, record, &[owner]).await?.is_empty() {
            return Err(Error::NotFound);
        }
        if let Some((column, _)) = place.owner {
            row.insert(column.to_owned(), owner.to_string().into());
        }
    }
    let fields = book.fields_of(&target);
    for (key, value) in draft.values {
        let Some(column) = place.column(&key, fields) else {
            continue;
        };
        let now = row.get(column);
        // What is masked was not typed.
        if masks::is_mask(&value) || now == Some(&value) {
            continue;
        }
        let mut typed = match value {
            Value::String(text) if text.trim().is_empty() => Value::Null,
            value => value,
        };
        let way = place.ways.iter().find(|way| way.key == key);
        if let Some(there) = way.and_then(|way| book.there(way)) {
            // Nothing tells that there is a record that they do not see.
            let id = typed.as_str().and_then(|id| id.parse::<Uuid>().ok());
            let to = owner_of(&book, there)?;
            let known = match id {
                Some(id) => links::names(&mut tx, to, &[id]).await?.contains_key(&id),
                None => false,
            };
            if !known {
                typed = Value::Null;
            }
        }
        row.insert(column.to_owned(), typed);
    }
    let Some(found) = plan.of_draft(&mut tx, &Value::Object(row)).await? else {
        return Ok(Json(FormulaResults::default()));
    };
    let calculated = fields.iter().filter(|field| field.is_calculated());
    let extended = calculated.filter_map(|field| {
        let value = found.get(field.column_name.as_ref()?)?;
        let value = match field.shown() {
            Some(shown) => masks::masked(value, shown),
            None => value.clone(),
        };
        Some((field.key.clone(), value))
    });
    Ok(Json(FormulaResults {
        extended: extended.collect(),
    }))
}
