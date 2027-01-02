//! The fields whose values are only told in part, such as an IBAN: « •••• 0189 ». See
//! [`crm_kernel::masks`] for what stands in their place everywhere.
//!
//! Nobody gets a whole value without saying so: whoever can asks for it, and the history of
//! the record tells it in the same transaction. If it cannot be written there, the value is
//! not given.

use std::collections::HashMap;

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Router, response::IntoResponse};
use crm_kernel::culture::{Labels, Names};
use crm_kernel::deeds::{Asks, Deed, Done, Place};
use crm_kernel::events::{self, BoxFuture, Column, ObjectType, Part};
use crm_kernel::fields::{Choice, Field as Asked, Kind};
use crm_kernel::http::{Json, Path};
use crm_kernel::masks::{self, MaskedColumn};
use crm_kernel::records::{RecordType, Values};
use crm_kernel::{Context, Db, Error, Follower, Permission, Result, TenantTx, auth};
use serde::{Deserialize, Serialize};
use sqlx::AssertSqlSafe;
use sqlx::types::Json as Jsonb;
use ts_rs::TS;
use uuid::Uuid;

use crate::{Field, Table, numbers, store};

pub const MASKED: Names = Names::new("Masqué", "Masked", "Oculto", "Maskiert", "Mascherato");
pub const VISIBLE: Names = Names::new(
    "Derniers caractères visibles",
    "Last visible characters",
    "Últimos caracteres visibles",
    "Letzte sichtbare Zeichen",
    "Ultimi caratteri visibili",
);
pub const SEEN_BY: Names = Names::new(
    "Qui peut voir en entier",
    "Who can see it whole",
    "Quién puede verlo entero",
    "Wer den ganzen Wert sehen kann",
    "Chi può vederlo per intero",
);
const FIELD: Names = Names::new("Champ", "Field", "Campo", "Feld", "Campo");

const SHOWN: &str = "shown_value";
pub const TABLE: &str = "schemas.shown_values";

/// Key of the action that gives a whole value.
pub const REVEAL: &str = "reveal";
/// What tells which one.
const VALUE: &str = "value";

pub const REVEALS: Names = Names::new("Afficher", "Show", "Mostrar", "Anzeigen", "Mostra");

crm_kernel::declare_events! { EVENTS:
    SHOWN_TO = "shown_value.created", Names::new(
        "Valeur masquée affichée",
        "Masked value shown",
        "Valor oculto mostrado",
        "Maskierter Wert angezeigt",
        "Valore mascherato mostrato",
    );
}

pub const OBJECT: ObjectType = ObjectType {
    name: SHOWN,
    names: Names::new(
        "Valeur affichée",
        "Shown value",
        "Valor mostrado",
        "Angezeigter Wert",
        "Valore mostrato",
    ),
    table: TABLE,
    list: None,
    id: "id",
    title: &["labels"],
    links: &[],
    fields: &[
        Column {
            key: "object",
            names: Names::new(
                "Type de fiche",
                "Type of record",
                "Tipo de ficha",
                "Art des Datensatzes",
                "Tipo di scheda",
            ),
        },
        Column {
            key: "labels",
            names: FIELD,
        },
        Column {
            key: "service",
            names: Names::new("Service", "Service", "Servicio", "Dienst", "Servizio"),
        },
    ],
    archivable: false,
    parts: &[],
    properties: None,
    events: EVENTS,
};

/// The history of a record tells who saw what it has.
pub const FOLLOWER: Follower = Follower {
    object: SHOWN,
    table: TABLE,
    to: &[("object", "record_id")],
};

/// The columns of the masked fields, the former ones and those of deleted fields included:
/// the history still has their values.
pub fn columns(tx: &mut TenantTx) -> BoxFuture<'_, Result<Vec<MaskedColumn>>> {
    Box::pin(async {
        let all: Vec<(String, i32)> = sqlx::query_as(
            "WITH told AS (
                 SELECT DISTINCT ON (row_id) row_id, (data ->> 'visible_characters')::int AS shown,
                     COALESCE((data ->> 'masked')::boolean, false) AS masked
                 FROM schemas.fields_history ORDER BY row_id, tracking_id DESC
             )
             SELECT DISTINCT h.data ->> 'column_name', t.shown
             FROM told t JOIN schemas.fields_history h USING (row_id)
             WHERE t.masked AND h.data ->> 'column_name' IS NOT NULL",
        )
        .fetch_all(tx.conn())
        .await?;
        let all = all.into_iter().map(|(column, shown)| MaskedColumn {
            column,
            shown: usize::try_from(shown).unwrap_or(0),
        });
        Ok(all.collect())
    })
}

/// Whether whoever asks can have the whole value of this field. A token of the company has
/// no role.
pub(crate) async fn can_see(tx: &mut TenantTx, field: &Field) -> Result<bool> {
    if tx.allows(Permission::Admin) {
        return Ok(true);
    }
    let role = auth::own_role(tx).await?;
    Ok(role.is_some_and(|role| field.seen_by.contains(&role)))
}

/// Those that they can have.
async fn seen(tx: &mut TenantTx) -> Result<Vec<Field>> {
    let mut all = store::all_fields(tx).await?;
    all.retain(|field| field.masked && field.archived_at.is_none());
    let mut kept = Vec::new();
    for field in all {
        if can_see(tx, &field).await? {
            kept.push(field);
        }
    }
    Ok(kept)
}

/// How many characters are told of the masked fields of this target, by key, to everyone:
/// whoever can see one whole asks for it in its record. Those that were archived or deleted
/// are there too: what held their values can still be read.
pub async fn masked_keys(tx: &mut TenantTx, target: &str) -> Result<HashMap<String, usize>> {
    let Some(schema) = store::id_for_target(tx, target).await? else {
        return Ok(HashMap::new());
    };
    let all: Vec<(String, i32)> = sqlx::query_as(
        "WITH told AS (
             SELECT DISTINCT ON (row_id) row_id, tracking_id, data
             FROM schemas.fields_history WHERE data ->> 'schema_id' = $1::text
             ORDER BY row_id, tracking_id DESC
         ), last AS (
             SELECT DISTINCT ON (t.data ->> 'key') t.data
             FROM told t LEFT JOIN schemas.fields f ON f.id = t.row_id AND f.archived_at IS NULL
             ORDER BY t.data ->> 'key', f.id IS NULL, t.tracking_id DESC
         )
         SELECT data ->> 'key', (data ->> 'visible_characters')::int
         FROM last WHERE (data ->> 'masked')::boolean",
    )
    .bind(schema)
    .fetch_all(tx.conn())
    .await?;
    let all = all.into_iter();
    Ok(all
        .map(|(key, shown)| (key, usize::try_from(shown).unwrap_or(0)))
        .collect())
}

/// A whole value that a record has.
struct Spot {
    field: Field,
    /// The row of the record, or the one of a linked table.
    row: Uuid,
    /// As programs name it.
    key: String,
    /// With what is told of the value.
    labels: Labels,
    value: String,
}

/// Where a record has values: its own row, and those of its linked tables.
struct Spread {
    target: &'static str,
    table: &'static str,
    /// The column that has the id of the record.
    owner: &'static str,
    part: Option<&'static Part>,
}

fn spreads(object: &ObjectType) -> Vec<Spread> {
    let own = object.properties.map(|one| Spread {
        target: one.target,
        table: object.table,
        owner: "id",
        part: None,
    });
    let parts = object.parts.iter().filter_map(|part| {
        Some(Spread {
            target: part.properties?.target,
            table: part.table,
            owner: part.owner,
            part: Some(part),
        })
    });
    own.into_iter().chain(parts).collect()
}

/// Those of a record that whoever asks can have. They already see the record.
async fn spots(tx: &mut TenantTx, record: &RecordType, id: Uuid) -> Result<Vec<Spot>> {
    let fields = seen(tx).await?;
    let mut found = Vec::new();
    if fields.is_empty() {
        return Ok(found);
    }
    for Spread {
        target,
        table,
        owner,
        part,
    } in spreads(record.object)
    {
        let Some(schema) = store::id_for_target(tx, target).await? else {
            continue;
        };
        for field in fields.iter().filter(|field| field.schema_id == schema) {
            let (Some(column), Some(shown)) = (&field.column_name, field.shown()) else {
                continue;
            };
            // Names only come from the code, or were checked when they were made.
            let rows: Vec<(Uuid, String)> = sqlx::query_as(AssertSqlSafe(format!(
                "SELECT id, \"{column}\" FROM {table}
                 WHERE {owner} = $1 AND \"{column}\" IS NOT NULL ORDER BY id"
            )))
            .bind(id)
            .fetch_all(tx.conn())
            .await?;
            found.extend(rows.into_iter().map(|(row, value)| Spot {
                key: match part {
                    Some(part) => format!("{}.{row}.{}", part.field, field.key),
                    None => format!("extended.{}", field.key),
                },
                labels: told(field, part, &masks::mask(&value, shown)),
                field: field.clone(),
                row,
                value,
            }));
        }
    }
    Ok(found)
}

/// « Bank details · IBAN · •••• 0189 ».
fn told(field: &Field, part: Option<&Part>, mask: &str) -> Labels {
    let any = field.labels.iter().next().map(|(_, name)| name);
    Labels::in_each(|language| {
        let name = field.labels.get(language).or(any).unwrap_or(&field.key);
        match part {
            Some(part) => format!("{} · {name} · {mask}", part.names.get(language)),
            None => format!("{name} · {mask}"),
        }
    })
}

/// A condition in SQL on the records of this table that a list is searched for, besides their
/// name: one of their numbers has this text, or one of their masked values is exactly it,
/// whatever its spaces. Part of a masked one never finds anything, nor does a value that the
/// person may not see whole. `id`: where the query has the id of the record. The text is its
/// first input.
pub async fn found_by_value(
    tx: &mut TenantTx,
    table: &Table,
    id: &str,
    text: Option<&str>,
) -> Result<String> {
    let text: String = (text.unwrap_or_default().chars())
        .filter(|one| !one.is_whitespace())
        .collect();
    let mut ids: Vec<Uuid> = Vec::new();
    if !text.is_empty() {
        let fields = seen(tx).await?;
        let all = tx.records().await?;
        let record = all.iter().find(|one| one.object.table == table.name);
        let spreads = match record {
            Some(record) if !fields.is_empty() => spreads(record.object),
            _ => Vec::new(),
        };
        for spread in spreads {
            let Some(schema) = store::id_for_target(tx, spread.target).await? else {
                continue;
            };
            let Spread { table, owner, .. } = spread;
            let fields = fields.iter().filter(|field| field.schema_id == schema);
            for column in fields.filter_map(|field| field.column_name.as_ref()) {
                let found: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(format!(
                    "SELECT {owner} FROM {table}
                     WHERE lower(regexp_replace(\"{column}\", '\\s', '', 'g')) = lower($1)"
                )))
                .bind(&text)
                .fetch_all(tx.conn())
                .await?;
                ids.extend(found);
            }
        }
    }
    let ids: Vec<_> = ids.iter().map(|id| format!("'{id}'")).collect();
    let mut all = match text.is_empty() {
        true => Vec::new(),
        false => numbers::found(tx, table, id).await?,
    };
    if !ids.is_empty() {
        all.push(format!("{id} = ANY (ARRAY[{}]::uuid[])", ids.join(", ")));
    }
    Ok(match all.is_empty() {
        true => "false".to_owned(),
        false => format!("({})", all.join(" OR ")),
    })
}

/// The history of a record says that someone had the whole value of one of its fields, or
/// that a service did. To call before it is given, in the same transaction.
pub async fn note(
    tx: &mut TenantTx,
    object: &str,
    record: Uuid,
    field: &Field,
    service: Option<&Labels>,
) -> Result<()> {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO schemas.shown_values (id, object, record_id, field_id, labels, service)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id)
    .bind(object)
    .bind(record)
    .bind(field.id)
    .bind(Jsonb(&field.labels))
    .bind(service.map(Jsonb))
    .execute(tx.conn())
    .await?;
    events::record_about(tx, SHOWN_TO, id, &[(object, record)]).await
}

pub async fn deeds(tx: &mut TenantTx, place: &Place) -> Result<Vec<Deed>> {
    let Some(one) = place.on.filter(|one| !one.closed) else {
        return Ok(Vec::new());
    };
    // Whoever cannot is not told that others can.
    let any = !spots(tx, &place.record, one.id).await?.is_empty();
    let deed = any.then(|| place.deed(tx, REVEAL, REVEALS, Permission::Member));
    Ok(deed.into_iter().collect())
}

pub async fn asks(tx: &mut TenantTx, place: &Place, key: &str) -> Result<Option<Asks>> {
    let Some(one) = place.on.filter(|_| key == REVEAL) else {
        return Ok(None);
    };
    let choices = spots(tx, &place.record, one.id).await?.into_iter();
    let choices = choices.map(|spot| Choice {
        key: spot.key,
        labels: spot.labels,
    });
    let field = Asked {
        choices: choices.collect(),
        ..Asked::new(VALUE, FIELD, Kind::Choice).required()
    };
    Ok(Some(Asks {
        fields: vec![field],
        ..Asks::default()
    }))
}

pub async fn act(
    tx: &mut TenantTx,
    place: &Place,
    key: &str,
    values: &Values,
) -> Result<Option<Done>> {
    let Some(one) = place.on.filter(|_| key == REVEAL) else {
        return Ok(None);
    };
    let asked = values.get(VALUE).and_then(|value| value.as_str());
    let spots = spots(tx, &place.record, one.id).await?.into_iter();
    let value = give(tx, place, one.id, spots, |spot| Some(&*spot.key) == asked).await?;
    Ok(Some(Done {
        shown: Some(value),
        ..Done::new(place.object(), one.id)
    }))
}

/// One of them, once it is written down.
async fn give(
    tx: &mut TenantTx,
    place: &Place,
    id: Uuid,
    mut spots: impl Iterator<Item = Spot>,
    asked: impl Fn(&Spot) -> bool,
) -> Result<String> {
    let spot = spots.find(|spot| asked(spot)).ok_or(Error::NotFound)?;
    note(tx, place.object(), id, &spot.field, None).await?;
    Ok(spot.value)
}

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/masked/seen", get(fields_seen))
        .route("/masked/{object}/{id}/reveal", post(reveal))
}

/// The masked fields whose whole values the person can have.
async fn fields_seen(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Uuid>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let fields = seen(&mut tx).await?.into_iter();
    Ok(Json(fields.map(|field| field.id).collect()))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct ValueToShow {
    field: Uuid,
    /// The row of a linked table that has it. Not needed if the record has a single one.
    #[ts(optional = nullable)]
    row: Option<Uuid>,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub(crate) struct WholeValue {
    pub(crate) value: String,
}

/// Gives a whole value, and has the history tell it.
async fn reveal(
    State(db): State<Db>,
    ctx: Context,
    Path((object, id)): Path<(String, Uuid)>,
    Json(asked): Json<ValueToShow>,
) -> Result<impl IntoResponse> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let place = Place::of(&mut tx, &object, Some(id)).await?;
    let mut deeds = deeds(&mut tx, &place).await?.into_iter();
    // The same refusal for who cannot and for what is not there.
    if let Some(off) = deeds.next().ok_or(Error::NotFound)?.off {
        return Err(off);
    }
    let spots = spots(&mut tx, &place.record, id).await?.into_iter();
    let value = give(&mut tx, &place, id, spots, |spot| {
        spot.field.id == asked.field && asked.row.is_none_or(|row| row == spot.row)
    });
    let value = value.await?;
    tx.commit().await?;
    Ok((
        [(axum::http::header::CACHE_CONTROL, "no-store")],
        Json(WholeValue { value }),
    ))
}
