//! The sets of zones that the company has, and the zones of each one.

use axum::extract::State;
use axum::http::StatusCode;
use crm_kernel::actions::Action;
use crm_kernel::culture::Names;
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::uses::{self, Setting};
use crm_kernel::{
    Context, Db, Error, Permission, Reason as Usual, Result, TenantTx, events, measures, text,
};
use h3o::CellIndex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::types::Json as Kept;
use ts_rs::TS;
use uuid::Uuid;

use super::computing::{self, Progress};
use super::files::{self, ZoneDraft, note};
use super::model::Column;
use crate::cells;
use crate::{Reason, objects};

#[derive(Clone, Copy, Debug, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
enum ZoneSetAction {
    Bring,
    Replace,
    Rename,
    Delete,
}

impl ZoneSetAction {
    const fn names(self) -> Names {
        match self {
            Self::Bring => Names::new(
                "Apporter un fichier de contours",
                "Bring a file of boundaries",
                "Aportar un archivo de contornos",
                "Datei mit Grenzen einbringen",
                "Porta un file di contorni",
            ),
            Self::Replace => Names::new(
                "Apporter une nouvelle version",
                "Bring a new version",
                "Aportar una nueva versión",
                "Neue Version einbringen",
                "Porta una nuova versione",
            ),
            Self::Rename => Names::new("Modifier", "Edit", "Modificar", "Bearbeiten", "Modifica"),
            Self::Delete => Names::new("Supprimer", "Delete", "Eliminar", "Löschen", "Elimina"),
        }
    }

    fn told(self, off: Option<&Error>) -> Action<Self> {
        Action::new(self, self.names(), off)
    }
}

#[derive(sqlx::FromRow)]
pub struct Set {
    pub id: Uuid,
    pub key: String,
    pub name: String,
    pub source: Option<String>,
    pub notice: Option<String>,
    pub columns: Kept<Vec<Column>>,
    pub zones: i32,
    pub file_name: String,
}

const SETS: &str =
    "SELECT id, key, name, source, notice, columns, zones, file_name FROM territories.zone_sets";

impl Set {
    pub async fn read(tx: &mut TenantTx, id: Uuid) -> Result<Self> {
        let found: Option<Self> =
            sqlx::query_as(sqlx::AssertSqlSafe(format!("{SETS} WHERE id = $1")))
                .bind(id)
                .fetch_optional(tx.conn())
                .await?;
        found.ok_or(Error::NotFound)
    }

    pub async fn all(tx: &mut TenantTx) -> Result<Vec<Self>> {
        let all = sqlx::query_as(sqlx::AssertSqlSafe(format!("{SETS} ORDER BY name")))
            .fetch_all(tx.conn())
            .await?;
        Ok(all)
    }
}

pub fn name_taken(error: sqlx::Error) -> Error {
    let taken = error
        .as_database_error()
        .and_then(|error| error.constraint());
    match taken {
        Some("zone_sets_name_key") => Error::conflict(Reason::ZoneSetNameTaken).on("name"),
        _ => error.into(),
    }
}

/// Refuses to take something from a set while guards or lists read it. `column`: key of one of
/// its properties, or the whole set.
pub async fn check_unused(tx: &mut TenantTx, set: &Set, column: Option<&str>) -> Result<()> {
    let setting = match column {
        None => Setting {
            kind: measures::OF_ZONES,
            within: "",
            key: &set.key,
        },
        Some(key) => Setting {
            kind: measures::OF_ZONE,
            within: &set.key,
            key,
        },
    };
    uses::check_none(tx, setting).await
}

#[derive(Serialize, TS)]
#[ts(export, rename = "ZoneSet")]
pub struct SetView {
    id: Uuid,
    key: String,
    name: String,
    source: Option<String>,
    notice: Option<String>,
    columns: Vec<Column>,
    zones: i32,
    file_name: String,
    /// What its map is drawn from.
    file_id: Uuid,
    /// How far its cells are since the levels changed. Until then, they are as before.
    computing: Option<Progress>,
    /// Zones that the levels of now leave without any cell.
    without_cells: i64,
    /// West, south, east, north.
    around: [f64; 4],
    replace: Action<ZoneSetAction>,
    rename: Action<ZoneSetAction>,
    delete: Action<ZoneSetAction>,
}

async fn told(tx: &mut TenantTx, ctx: &Context, set: Set) -> Result<SetView> {
    type File = (Uuid, i32, f64, f64, f64, f64);
    let (file_id, features, west, south, east, north): File = sqlx::query_as(
        "SELECT f.id, f.features, min(c.west), min(c.south), max(c.east), max(c.north)
         FROM territories.zone_files f JOIN territories.contours c ON c.file_id = f.id
         WHERE f.set_id = $1 AND f.state = 'current' GROUP BY f.id",
    )
    .bind(set.id)
    .fetch_one(tx.conn())
    .await?;
    let without_cells = sqlx::query_scalar(
        "SELECT count(*) FROM territories.zones z
              JOIN territories.computations c ON c.file_id = $2 AND c.active
              JOIN territories.zone_sizes s ON s.computation = c.id AND s.number = z.number
         WHERE z.set_id = $1 AND s.cells = 0",
    )
    .bind(set.id)
    .bind(file_id)
    .fetch_one(tx.conn())
    .await?;
    let off = ctx.require(Permission::Admin).err();
    Ok(SetView {
        computing: computing::progress(tx, file_id, features).await?,
        id: set.id,
        key: set.key,
        name: set.name,
        source: set.source,
        notice: set.notice,
        columns: set.columns.0,
        zones: set.zones,
        file_name: set.file_name,
        file_id,
        without_cells,
        around: [west, south, east, north],
        replace: ZoneSetAction::Replace.told(off.as_ref()),
        rename: ZoneSetAction::Rename.told(off.as_ref()),
        delete: ZoneSetAction::Delete.told(off.as_ref()),
    })
}

pub async fn view(tx: &mut TenantTx, ctx: &Context, id: Uuid) -> Result<SetView> {
    let set = Set::read(tx, id).await?;
    told(tx, ctx, set).await
}

#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct ZoneSets {
    sets: Vec<SetView>,
    /// Files that were sent and wait to be saved. Only for administrators.
    drafts: Vec<ZoneDraft>,
    bring: Action<ZoneSetAction>,
}

/// Every member can read them, as the other settings.
pub(super) async fn list(State(db): State<Db>, ctx: Context) -> Result<Json<ZoneSets>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let mut sets = Vec::new();
    for set in Set::all(&mut tx).await? {
        sets.push(told(&mut tx, &ctx, set).await?);
    }
    let off = ctx.require(Permission::Admin).err();
    let drafts = match off {
        Some(_) => Vec::new(),
        None => files::drafts(&mut tx).await?,
    };
    Ok(Json(ZoneSets {
        sets,
        drafts,
        bring: ZoneSetAction::Bring.told(off.as_ref()),
    }))
}

pub(super) async fn show(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<SetView>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(view(&mut tx, &ctx, id).await?))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub(super) struct ZoneSetInput {
    name: String,
    source: Option<String>,
    notice: Option<String>,
}

pub(super) async fn change(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<ZoneSetInput>,
) -> Result<Json<SetView>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let changed = sqlx::query(
        "UPDATE territories.zone_sets
         SET name = $2, source = $3, notice = $4, version = version + 1
         WHERE id = $1 AND (name, source, notice) IS DISTINCT FROM ($2, $3, $4)",
    )
    .bind(id)
    .bind(text::required("name", input.name)?)
    .bind(text::optional("source", input.source)?)
    .bind(note("notice", input.notice)?)
    .execute(tx.conn())
    .await
    .map_err(name_taken)?;
    if changed.rows_affected() > 0 {
        events::record(&mut tx, objects::ZONE_SET_UPDATED, id).await?;
    }
    let view = view(&mut tx, &ctx, id).await?;
    tx.commit().await?;
    Ok(Json(view))
}

pub(super) async fn delete(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let set = Set::read(&mut tx, id).await?;
    check_unused(&mut tx, &set, None).await?;
    // Its cells are erased behind: there can be millions.
    sqlx::query("UPDATE territories.zone_files SET state = 'gone' WHERE set_id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    sqlx::query("DELETE FROM territories.zone_sets WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(&mut tx, objects::ZONE_SET_DELETED, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub(super) struct ZonesQuery {
    search: Option<String>,
    limit: Option<i64>,
    #[serde(default)]
    offset: i64,
}

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
struct Zone {
    id: Uuid,
    /// Its identifier.
    code: String,
    title: String,
    /// By key of a property of the set.
    #[ts(type = "Record<string, string | number | boolean>")]
    properties: Value,
    /// How many of the smallest cells it has.
    #[ts(type = "number")]
    cells: i64,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub(super) struct ZonePage {
    items: Vec<Zone>,
    #[ts(type = "number")]
    total: i64,
}

/// « 50 % » is not a pattern.
pub fn pattern(search: &str) -> String {
    let plain = search.replace('\\', "\\\\");
    format!("%{}%", plain.replace('%', "\\%").replace('_', "\\_"))
}

pub(super) async fn zones(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Query(query): Query<ZonesQuery>,
) -> Result<Json<ZonePage>> {
    let limit = query.limit.unwrap_or(50);
    if !(1..=200).contains(&limit) || query.offset < 0 {
        return Err(Error::invalid(Usual::OutOfRange { min: 1, max: 200 }).on("limit"));
    }
    let search = text::optional("search", query.search)?;
    let search = search.as_deref().map(pattern);
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Set::read(&mut tx, id).await?;
    let found = "FROM territories.zones z
                 WHERE z.set_id = $1 AND ($2::text IS NULL OR z.code ILIKE $2 OR z.title ILIKE $2)";
    let total = sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) {found}")))
        .bind(id)
        .bind(&search)
        .fetch_one(tx.conn())
        .await?;
    let items = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT z.id, z.code, z.title, z.properties, COALESCE((
             SELECT s.cells FROM territories.zone_files f
                  JOIN territories.computations c ON c.file_id = f.id AND c.active
                  JOIN territories.zone_sizes s ON s.computation = c.id AND s.number = z.number
             WHERE f.set_id = z.set_id AND f.state = 'current'), 0) AS cells
         {found} ORDER BY z.code LIMIT $3 OFFSET $4"
    )))
    .bind(id)
    .bind(&search)
    .bind(limit)
    .bind(query.offset)
    .fetch_all(tx.conn())
    .await?;
    Ok(Json(ZonePage { items, total }))
}

/// The zone of a place, in one of the sets.
#[derive(Clone, Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct ZoneOfPlace {
    /// Key of the set.
    pub set: String,
    pub set_name: String,
    pub id: Uuid,
    pub code: String,
    pub title: String,
    #[ts(type = "Record<string, string | number | boolean>")]
    pub properties: Value,
}

/// The zones where this cell is, one at most in each set.
pub async fn of_cell(tx: &mut TenantTx, cell: CellIndex) -> Result<Vec<ZoneOfPlace>> {
    let zones = sqlx::query_as(
        "SELECT s.key AS set, s.name AS set_name, z.id, z.code, z.title, z.properties
         FROM territories.zone_sets s
              JOIN territories.zones z ON z.id = territories.zone_at(s.id, $1)
         ORDER BY s.name",
    )
    .bind(cells::stored(cell))
    .fetch_all(tx.conn())
    .await?;
    Ok(zones)
}
