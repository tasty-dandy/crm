//! How the records of the objects of a tenant are listed: see [`crm_kernel::views`].

use crm_guards::Narrowing;
use crm_kernel::culture::Names;
use crm_kernel::records::RecordType;
use crm_kernel::views::{Asked, Column, Kind, Line, Lines, Listing, Sheet, Sort as Told};
use crm_kernel::{IN_CHARGE, Result, TenantTx, views};
use crm_schemas::{Own, columns, named_values};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::model::Record;
use crate::store::{self, Filter, Sort};

/// The fields that every one of them has.
pub const OWN: [&str; 2] = ["name", IN_CHARGE.key];

const CREATED: Names = Names::new(
    "Créée le",
    "Created on",
    "Creada el",
    "Angelegt am",
    "Creata il",
);
const UPDATED: Names = Names::new(
    "Modifiée le",
    "Changed on",
    "Modificada el",
    "Geändert am",
    "Modificata il",
);

/// The first one is the usual one.
const SORTS: [(&str, Sort, Names); 5] = [
    (
        "name",
        Sort::Name,
        Names::new(
            "Nom, de A à Z",
            "Name, A to Z",
            "Nombre, de la A a la Z",
            "Name, von A bis Z",
            "Nome, dalla A alla Z",
        ),
    ),
    (
        "-name",
        Sort::Name,
        Names::new(
            "Nom, de Z à A",
            "Name, Z to A",
            "Nombre, de la Z a la A",
            "Name, von Z bis A",
            "Nome, dalla Z alla A",
        ),
    ),
    (
        "-created_at",
        Sort::CreatedAt,
        Names::new(
            "Les dernières créées",
            "Last created first",
            "Las últimas creadas",
            "Zuletzt angelegte zuerst",
            "Le ultime create",
        ),
    ),
    (
        "created_at",
        Sort::CreatedAt,
        Names::new(
            "Les premières créées",
            "First created first",
            "Las primeras creadas",
            "Zuerst angelegte zuerst",
            "Le prime create",
        ),
    ),
    (
        "-updated_at",
        Sort::UpdatedAt,
        Names::new(
            "Les dernières modifiées",
            "Last changed first",
            "Las últimas modificadas",
            "Zuletzt geänderte zuerst",
            "Le ultime modificate",
        ),
    ),
];

pub async fn listing(tx: &mut TenantTx, own: &'static Own) -> Result<Listing> {
    let record: RecordType = views::record(tx, own.object.object.name).await?;
    let in_charge = record.column(IN_CHARGE.key)?;
    let moments = || {
        [
            Column::new("created_at", CREATED, Kind::Moment),
            Column::new("updated_at", UPDATED, Kind::Moment),
        ]
    };
    let definition = own.table.definition(tx).await?;
    let mut all = vec![record.column("name")?];
    all.extend(columns(tx, definition.as_ref(), &OWN).await?);
    all.push(in_charge.clone());
    all.extend(moments());
    let mut filters = vec![in_charge];
    filters.extend(crm_schemas::people_filters(tx, &own.table).await?);
    let mut sorts = SORTS.map(|(key, _, names)| Told::new(key, names)).to_vec();
    sorts.extend(crm_schemas::calculated_sorts(tx, &own.table).await?);
    Ok(Listing {
        columns: all,
        filters,
        sorts,
        head: moments().into(),
    })
}

pub async fn lines(tx: &mut TenantTx, own: &'static Own, asked: &Asked) -> Result<Lines> {
    let sort = asked.sort.as_deref();
    let (order, descending) = match SORTS.iter().find(|(key, ..)| Some(*key) == sort) {
        Some((key, sort, _)) => (*sort, key.starts_with('-')),
        None => (Sort::Name, false),
    };
    let filter = Filter {
        search: asked.search.clone(),
        assigned_user_id: asked.id(IN_CHARGE.key)?,
        off_rule: asked.off_rule,
        counted_by: asked.counted_by.clone(),
        by: crm_schemas::by_field(sort, false),
        narrowing: Narrowing::of(asked),
        people: crm_schemas::people_asked(&asked.filters),
        archived: asked.archived,
        sort: order,
        descending,
        limit: asked.page.limit,
        offset: asked.page.offset,
    };
    let ctx = tx.context().clone();
    let (records, total) = store::list(tx, &ctx, own, &filter).await?;
    let lines = records.into_iter().map(|one| {
        let mut values = named_values(&OWN, one.extended);
        values.insert("name".to_owned(), json!(one.record.name));
        values.insert(IN_CHARGE.key.to_owned(), json!(one.record.assigned_user_id));
        values.extend(moments(&one.record));
        Line {
            id: Some(one.record.id),
            values,
        }
    });
    Ok(Lines {
        lines: lines.collect(),
        total,
    })
}

fn moments(record: &Record) -> Map<String, Value> {
    let moments = [
        ("created_at", record.created_at),
        ("updated_at", record.updated_at),
    ];
    let moments = moments.into_iter();
    moments
        .map(|(key, moment)| (key.to_owned(), json!(moment)))
        .collect()
}

pub async fn sheet(tx: &mut TenantTx, own: &'static Own, id: Uuid) -> Result<Sheet> {
    let record = store::get(tx, own, id).await?;
    Ok(Sheet {
        values: moments(&record),
        name: record.name,
        version: record.version,
        in_charge: record.assigned_user_id,
        created_at: record.created_at,
        updated_at: record.updated_at,
        archived_at: record.archived_at,
    })
}
