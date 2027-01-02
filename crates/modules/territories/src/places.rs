//! What the territory says of a place, and of the addresses of a record.

use axum::Router;
use axum::extract::State;
use axum::routing::get;
use crm_kernel::files::visible_records;
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::{Context, Db, Error, Permission, Reason as Usual, Result, TenantTx};
use serde::{Deserialize, Serialize};
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use crate::cells::{self, Cell};
use crate::grid::{Levels, levels};
use crate::zones::{self, ZoneOfPlace};

pub(crate) fn routes() -> Router<Db> {
    Router::new()
        .route("/place", get(place))
        .route("/records/{object}/{id}", get(record))
}

#[derive(Deserialize)]
struct Asked {
    latitude: f64,
    longitude: f64,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "TerritoryPlace")]
struct Place {
    /// From the largest to the smallest.
    cells: Vec<Cell>,
    /// One at most in each set.
    zones: Vec<ZoneOfPlace>,
}

async fn known(tx: &mut TenantTx, now: Levels, latitude: f64, longitude: f64) -> Result<Place> {
    let Some(cell) = cells::at(latitude, longitude, now.smallest) else {
        let (min, max, name) = match (-90.0..=90.0).contains(&latitude) {
            true => (-180, 180, "longitude"),
            false => (-90, 90, "latitude"),
        };
        return Err(Error::invalid(Usual::OutOfRange { min, max }).on(name));
    };
    Ok(Place {
        cells: cells::up(cell, now.largest),
        zones: zones::of_cell(tx, cell).await?,
    })
}

/// Of a place, whoever is there.
async fn place(
    State(db): State<Db>,
    ctx: Context,
    Query(asked): Query<Asked>,
) -> Result<Json<Place>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let now = levels(&mut tx).await?;
    let place = known(&mut tx, now, asked.latitude, asked.longitude).await?;
    Ok(Json(place))
}

/// An address of a record. Without a position, it has no cell and is in no zone.
#[derive(Serialize, TS)]
#[ts(export, rename = "TerritoryAddress")]
struct Address {
    id: Uuid,
    /// The one that tells where the record is.
    is_main: bool,
    latitude: Option<f64>,
    longitude: Option<f64>,
    #[serde(flatten)]
    place: Place,
}

/// Of the addresses of a record, whatever its type.
async fn record(
    State(db): State<Db>,
    ctx: Context,
    Path((object, id)): Path<(String, Uuid)>,
) -> Result<Json<Vec<Address>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    if visible_records(&mut tx, &object, &[id]).await?.is_empty() {
        return Err(Error::NotFound);
    }
    let now = levels(&mut tx).await?;
    let mut all = Vec::new();
    for located in tx.located() {
        let Some((latitude, longitude)) = located.position.filter(|_| located.object == object)
        else {
            continue;
        };
        type Row = (Uuid, bool, Option<f64>, Option<f64>);
        let rows: Vec<Row> = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT id, {main}, {latitude}, {longitude} FROM {table}
             WHERE {owner} = $1 ORDER BY {main} DESC, id",
            main = located.is_main,
            table = located.table,
            owner = located.owner,
        )))
        .bind(id)
        .fetch_all(tx.conn())
        .await?;
        for (id, is_main, latitude, longitude) in rows {
            let place = match latitude.zip(longitude) {
                Some((latitude, longitude)) => known(&mut tx, now, latitude, longitude).await?,
                None => Place {
                    cells: Vec::new(),
                    zones: Vec::new(),
                },
            };
            all.push(Address {
                id,
                is_main,
                latitude,
                longitude,
                place,
            });
        }
    }
    Ok(Json(all))
}
