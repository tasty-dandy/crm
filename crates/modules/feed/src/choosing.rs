//! Where the administrators choose what is exposed: « Données pour les rapports », in the
//! settings.

use std::collections::{BTreeMap, HashSet};

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use crm_kernel::actions::Action;
use crm_kernel::auth::{Reader, readers};
use crm_kernel::culture::{Labels, Names};
use crm_kernel::http::{Json, Path};
use crm_kernel::{Context, Db, Error, Permission, Result, TenantTx, events, settings_lock};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::exposure::{Chosen, Exposed};
use crate::tables::{self, Column, Kind, PEOPLE, Table, Type};
use crate::{Reason, objects, views};

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/exposure", get(show).put(change))
        .route("/copies/{object}", get(copies))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FeedAction {
    ChangeExposure,
    AddView,
    UpdateView,
    DeleteView,
    LinkSnowflake,
    TrySnowflake,
    SendToSnowflake,
    UnlinkSnowflake,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "DataExposure")]
struct Exposure {
    objects: Vec<Object>,
    /// The keys that read it.
    readers: Vec<Reader>,
    change: Action<FeedAction>,
}

/// A type of record that can be exposed.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ExposedObject")]
struct Object {
    object: String,
    /// Several of its records.
    labels: Labels,
    /// Name of the module of the company that it is in. None for those of the program.
    module: Option<Labels>,
    exposed: bool,
    /// The tables that go with it.
    with: Vec<Labels>,
    /// The lists that some of its columns choose from: they go with them.
    lists: Vec<Labels>,
    columns: Vec<Shown>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ExposedColumn")]
struct Shown {
    /// What to choose it by. None for an identifier, that always comes out.
    key: Option<String>,
    labels: Labels,
    /// The table that goes with the records where it is, if it is not theirs.
    table: Option<Labels>,
    /// It has a table of its own: any number of values.
    several: bool,
    /// It tells who someone is.
    personal: bool,
    /// It comes out, or would if the records did.
    included: bool,
    /// It came after the last choice.
    is_new: bool,
}

async fn show(State(db): State<Db>, ctx: Context) -> Result<Json<Exposure>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let exposed = Exposed::read(&mut tx).await?;
    let tables = tables::all(&mut tx).await?;
    let modules = crm_schemas::module_names(&mut tx).await?;
    let lock = settings_lock(&mut tx).await?;
    let change = Names::new(
        "Changer les données exposées",
        "Change the exposed data",
        "Cambiar los datos expuestos",
        "Freigegebene Daten ändern",
        "Cambia i dati esposti",
    );
    let objects = tables.iter().filter(|table| table.kind == Kind::Record);
    let objects = objects.filter_map(|table| {
        let object = table.object.as_deref()?;
        let module = crm_schemas::module_of(object).and_then(|key| modules.get(key));
        Some(shown(&tables, table, object, module.cloned(), &exposed))
    });
    Ok(Json(Exposure {
        objects: objects.collect(),
        readers: readers(&mut tx).await?,
        change: Action::new(FeedAction::ChangeExposure, change, lock.any.as_ref()),
    }))
}

/// The tables of a type of record, its own first.
fn tables_of<'a>(tables: &'a [Table], object: &'a str) -> impl Iterator<Item = &'a Table> {
    let of = tables.iter();
    of.filter(move |table| table.object.as_deref() == Some(object))
}

/// What an administrator chooses in a type of record: each column, with its table. Not the
/// dates of the linked tables, that are those of the record.
fn columns_of<'a>(
    tables: &'a [Table],
    object: &'a str,
) -> impl Iterator<Item = (&'a Table, &'a Column)> {
    let mut seen = HashSet::new();
    let all = tables_of(tables, object);
    let all = all.flat_map(|table| table.columns.iter().map(move |column| (table, column)));
    all.filter(move |(table, column)| match &column.choice {
        Some(choice) => seen.insert(choice),
        None => table.kind == Kind::Record,
    })
}

fn shown(
    tables: &[Table],
    main: &Table,
    object: &str,
    module: Option<Labels>,
    exposed: &Exposed,
) -> Object {
    let chosen = exposed.of(object);
    // Where a field with several values is, rather than the table that has them.
    let holder = |table: &Table| match &table.choice {
        Some((choice, _)) => {
            let holder = choice.rsplit_once('.').map_or("", |(holder, _)| holder);
            tables.iter().find(|one| one.name == holder)
        }
        None => tables.iter().find(|one| one.name == table.name),
    };
    let columns = columns_of(tables, object).map(|(table, column)| {
        let holder = holder(table).filter(|holder| holder.name != main.name);
        Shown {
            key: column.choice.clone(),
            labels: match &table.choice {
                Some((_, labels)) => labels.clone(),
                None => column.labels.clone(),
            },
            table: holder.map(|holder| holder.labels.clone()),
            several: table.kind == Kind::Values,
            personal: column.personal,
            included: match chosen {
                Some(_) => exposed.lets_out(object, column),
                // What is proposed: what tells who someone is waits for a choice.
                None => !column.personal || column.choice.is_none(),
            },
            is_new: exposed.is_new(object, column),
        }
    });
    let columns: Vec<_> = columns.collect();
    let with = tables_of(tables, object)
        .filter(|table| matches!(table.kind, Kind::Linked | Kind::Relation))
        .map(|table| table.labels.clone());
    let links: HashSet<_> = tables_of(tables, object)
        .flat_map(|table| &table.columns)
        .filter(|column| column.kind == Type::Text)
        .filter_map(|column| column.link.as_ref())
        .map(|link| &link.table)
        .collect();
    let lists = tables.iter().filter(|table| links.contains(&table.name));
    Object {
        object: object.to_owned(),
        labels: main.labels.clone(),
        module,
        exposed: chosen.is_some(),
        with: with.collect(),
        lists: lists.map(|list| list.labels.clone()).collect(),
        columns,
    }
}

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "DataExposureInput")]
struct Input {
    /// Those that are exposed: nothing comes out of the others.
    objects: Vec<ObjectInput>,
}

/// A column in neither came after the page was opened: it stays new.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ExposedObjectInput")]
struct ObjectInput {
    object: String,
    included: Vec<String>,
    excluded: Vec<String>,
}

async fn change(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<Input>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    // One choice at a time, and no field is changed meanwhile.
    crm_schemas::lock_structure(&mut tx).await?;
    let before = Exposed::read(&mut tx).await?;
    let tables = tables::all(&mut tx).await?;
    let mut wanted = BTreeMap::new();
    for one in input.objects {
        let chosen = checked(&tables, one)?;
        wanted.insert(chosen.object.clone(), chosen);
    }
    for old in before.all() {
        // One that is archived for now is on no screen: nobody took it away.
        let shown = tables_of(&tables, &old.object).next().is_some();
        if shown && !wanted.contains_key(&old.object) {
            sqlx::query("DELETE FROM feed.exposed_objects WHERE id = $1")
                .bind(old.id)
                .execute(tx.conn())
                .await?;
            events::record(&mut tx, objects::EXPOSURE_DELETED, old.id).await?;
        }
    }
    for chosen in wanted.values() {
        save(&mut tx, before.of(&chosen.object), chosen).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

fn checked(tables: &[Table], input: ObjectInput) -> Result<Chosen> {
    let unknown = || Error::invalid(Reason::UnknownExposedObject).on("object");
    if tables_of(tables, &input.object).next().is_none() {
        return Err(unknown());
    }
    let mut known = BTreeMap::new();
    for (_, column) in columns_of(tables, &input.object) {
        if let Some(choice) = &column.choice {
            known.insert(choice.as_str(), column);
        }
    }
    let mut fields = HashSet::new();
    let mut named = HashSet::new();
    for name in input.included.iter().chain(&input.excluded) {
        let column = known.get(name.as_str()).filter(|_| named.insert(name));
        let Some(column) = column else {
            let name = name.clone();
            return Err(Error::invalid(Reason::UnknownExposedColumn { name }).on("columns"));
        };
        fields.extend(column.added.iter().copied());
    }
    // In the same order whatever was sent: nothing changed then.
    let sorted = |mut all: Vec<_>| {
        all.sort();
        all
    };
    let mut fields: Vec<_> = fields.into_iter().collect();
    fields.sort();
    Ok(Chosen {
        id: Uuid::now_v7(),
        included: sorted(input.included),
        excluded: sorted(input.excluded),
        object: input.object,
        fields,
    })
}

async fn save(tx: &mut TenantTx, before: Option<&Chosen>, chosen: &Chosen) -> Result<()> {
    let same = |old: &&Chosen| {
        old.included == chosen.included
            && old.excluded == chosen.excluded
            && old.fields == chosen.fields
    };
    if before.as_ref().is_some_and(same) {
        return Ok(());
    }
    let id = before.map_or(chosen.id, |old| old.id);
    sqlx::query(
        "INSERT INTO feed.exposed_objects (id, object, included, excluded, fields)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (id) DO UPDATE SET included = excluded.included,
             excluded = excluded.excluded, fields = excluded.fields",
    )
    .bind(id)
    .bind(&chosen.object)
    .bind(&chosen.included)
    .bind(&chosen.excluded)
    .bind(&chosen.fields)
    .execute(tx.conn())
    .await?;
    let event = match before {
        Some(_) => objects::EXPOSURE_UPDATED,
        None => objects::EXPOSURE_CREATED,
    };
    events::record(tx, event, id).await
}

/// Names of the keys that read what tells who someone is in a type of record: what they
/// read is kept elsewhere, and nothing here takes it back.
async fn copies(
    State(db): State<Db>,
    ctx: Context,
    Path(object): Path<String>,
) -> Result<Json<Vec<String>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let exposed = Exposed::read(&mut tx).await?;
    let tables = tables::all(&mut tx).await?;
    let main = tables_of(&tables, &object).next().ok_or(Error::NotFound)?;
    ctx.require(main.read)?;
    let out = columns_of(&tables, &object)
        .any(|(_, column)| column.personal && exposed.lets_out(&object, column));
    let views = views::all(&mut tx).await?;
    let out = out || (views.iter()).any(|view| views::tells_who(view, &tables, &object));
    let readers = match out && object != PEOPLE {
        true => readers(&mut tx).await?,
        false => Vec::new(),
    };
    let names = readers.into_iter().map(|reader| reader.name);
    Ok(Json(names.collect()))
}
