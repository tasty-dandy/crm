//! The territory of a tenant, cut in the cells of H3: a standard that covers the globe with
//! hexagons of several sizes.
//!
//! - Its administrators choose the sizes that it works with: see [`grid`].
//! - Any address that has a position has a cell of each size: see [`positions`].
//! - Its sets of zones say what it knows of these cells, as their postal codes: see [`zones`].

mod cells;
mod grid;
mod objects;
mod places;
mod positions;
mod reason;
mod zones;

use std::collections::HashMap;

use axum::Router;

use crm_kernel::events::{BoxFuture, ObjectType};
use crm_kernel::measures::Measure;
use crm_kernel::structure::Block;
use crm_kernel::{
    CopiedTable, Db, Migration, Module, Result, SettingsState, SettingsTable, TenantTx,
};

pub use cells::Cell;
pub use grid::{Levels, levels};
pub use positions::cells_of;
pub use reason::Reason;
pub use zones::ZoneOfPlace;

const GRID: &str = "territories.grid";

pub struct Territories;

impl Module for Territories {
    fn name(&self) -> &'static str {
        "territories"
    }

    fn migrations(&self) -> &'static [Migration] {
        &[
            Migration {
                version: 1,
                sql: include_str!("../migrations/0001_grid.sql"),
            },
            Migration {
                version: 2,
                sql: include_str!("../migrations/0002_zones.sql"),
            },
        ]
    }

    fn objects(&self) -> &'static [ObjectType] {
        &objects::OBJECTS
    }

    fn settings(&self) -> &'static [SettingsTable] {
        const { &[SettingsTable::new(GRID).named_by(&["id"])] }
    }

    fn check_settings(&self, settings: &SettingsState, _: &[Block]) -> Result<()> {
        grid::check_settings(settings)
    }

    fn derived(&self) -> &'static [&'static str] {
        &[
            "territories.positions",
            "territories.computed",
            // These three cannot be made again, and a copy has them. Their history would be as
            // large as the files: that of the set says enough.
            "territories.zone_files",
            "territories.contours",
            "territories.zones",
            "territories.computations",
            "territories.zone_cells",
            "territories.zone_sizes",
            "territories.overlaps",
        ]
    }

    /// Too large for the settings, which go to a git repository: they are brought where they are
    /// used, and a copy has them.
    fn unlocked(&self) -> &'static [&'static str] {
        &["territories.zone_sets"]
    }

    /// The cells are worked out again there.
    fn copied(&self, _: &SettingsState) -> Vec<CopiedTable> {
        vec![
            CopiedTable::new("territories.zone_sets"),
            CopiedTable::new("territories.zone_files")
                .only("territories.zone_files.state = 'current'".to_owned()),
            CopiedTable::new("territories.contours"),
            CopiedTable::new("territories.zones"),
        ]
    }

    fn measures<'a>(
        &'a self,
        tx: &'a mut TenantTx,
    ) -> BoxFuture<'a, Result<HashMap<String, Vec<Measure>>>> {
        Box::pin(zones::measures(tx))
    }

    fn settle<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<()>> {
        Box::pin(positions::settle(tx))
    }

    fn work<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<bool>> {
        Box::pin(async move { Ok(positions::work(tx).await? || zones::work(tx).await?) })
    }

    fn routes(&self) -> Router<Db> {
        grid::routes()
            .merge(places::routes())
            .merge(zones::routes())
    }
}
