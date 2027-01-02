//! The sizes of cells that a tenant works with. Its administrators choose the largest and the
//! smallest: everything between the two can be used.

use axum::Router;
use axum::extract::State;
use axum::routing::get;
use crm_kernel::actions::Action;
use crm_kernel::culture::Names;
use crm_kernel::http::Json;
use crm_kernel::{Context, Db, Error, Permission, Result, SettingsState, TenantTx, events};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;
use uuid::Uuid;

use crate::cells::{self, LEVELS};
use crate::{GRID, Reason, objects, positions};

/// Of its only row: see the migration.
const ID: Uuid = Uuid::from_u128(0x7e77_1702_1e50_4000_8000_0000_0000_0001);

pub(crate) fn routes() -> Router<Db> {
    Router::new().route("/grid", get(show).put(change))
}

/// A greater level has smaller cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::FromRow, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "TerritoryLevels")]
pub struct Levels {
    /// Of the largest cells.
    pub largest: i16,
    /// Of the smallest ones.
    pub smallest: i16,
}

/// Until someone chooses.
const FIRST: Levels = Levels {
    largest: 4,
    smallest: 9,
};

impl Levels {
    fn check(self) -> Result<Self> {
        for (name, level) in [("largest", self.largest), ("smallest", self.smallest)] {
            if !LEVELS.contains(&level) {
                let (least, most) = (*LEVELS.start(), *LEVELS.end());
                return Err(Error::invalid(Reason::LevelOutOfRange { least, most }).on(name));
            }
        }
        if self.largest > self.smallest {
            return Err(Error::invalid(Reason::LevelsReversed).on("smallest"));
        }
        Ok(self)
    }
}

pub async fn levels(tx: &mut TenantTx) -> Result<Levels> {
    let chosen = sqlx::query_as("SELECT largest, smallest FROM territories.grid")
        .fetch_optional(tx.conn())
        .await?;
    Ok(chosen.unwrap_or(FIRST))
}

/// Of settings that come from elsewhere.
pub(crate) fn check_settings(settings: &SettingsState) -> Result<()> {
    let level = |row: &Value, name: &str| row[name].as_i64().and_then(|n| i16::try_from(n).ok());
    for row in settings.get(GRID).into_iter().flatten() {
        let unread = || Error::Internal(format!("unread row of {GRID}"));
        Levels {
            largest: level(row, "largest").ok_or_else(unread)?,
            smallest: level(row, "smallest").ok_or_else(unread)?,
        }
        .check()?;
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "TerritoryGridAction")]
enum GridAction {
    Save,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "TerritoryGrid")]
struct Grid {
    chosen: Levels,
    /// Those that can be chosen, from the largest cells.
    levels: Vec<Level>,
    save: Action<GridAction>,
    /// How far the cells are since the smallest level changed. `None` once all are done.
    computing: Option<positions::Progress>,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "TerritoryLevel")]
struct Level {
    level: i16,
    /// Mean one of its cells, in square kilometres.
    area: f64,
}

async fn told(tx: &mut TenantTx, ctx: &Context) -> Result<Grid> {
    let off = match ctx.require(Permission::Admin) {
        Err(error) => Some(error),
        Ok(()) => crm_kernel::settings_lock(tx).await?.any,
    };
    let names = Names::new("Enregistrer", "Save", "Guardar", "Speichern", "Salva");
    let chosen = levels(tx).await?;
    Ok(Grid {
        chosen,
        levels: LEVELS
            .map(|level| Level {
                level,
                area: cells::area(level),
            })
            .collect(),
        save: Action::new(GridAction::Save, names, off.as_ref()),
        computing: positions::progress(tx, chosen.smallest).await?,
    })
}

/// Every member can read them, as the other settings.
async fn show(State(db): State<Db>, ctx: Context) -> Result<Json<Grid>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(told(&mut tx, &ctx).await?))
}

async fn change(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<Levels>,
) -> Result<Json<Grid>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let wanted = input.check()?;
    positions::lock(&mut tx).await?;
    if levels(&mut tx).await? != wanted {
        sqlx::query(
            "INSERT INTO territories.grid (id, largest, smallest) VALUES ($1, $2, $3)
             ON CONFLICT (id) DO UPDATE
             SET largest = excluded.largest, smallest = excluded.smallest",
        )
        .bind(ID)
        .bind(wanted.largest)
        .bind(wanted.smallest)
        .execute(tx.conn())
        .await?;
        events::record(&mut tx, objects::GRID_UPDATED, ID).await?;
    }
    let told = told(&mut tx, &ctx).await?;
    tx.commit().await?;
    Ok(Json(told))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_smallest_cells_are_never_the_largest() {
        let check = |largest, smallest| Levels { largest, smallest }.check();
        for (largest, smallest) in [(4, 9), (3, 9), (7, 7)] {
            assert!(check(largest, smallest).is_ok());
        }
        assert_eq!(check(8, 5).unwrap_err().field(), Some("smallest"));
        assert_eq!(check(2, 5).unwrap_err().field(), Some("largest"));
        assert_eq!(check(5, 10).unwrap_err().field(), Some("smallest"));
    }
}
