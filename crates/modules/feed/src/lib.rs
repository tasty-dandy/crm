//! The CRM as a source of data for the programs that make reports: Excel, Power BI, and any
//! other that reads OData V4.
//!
//! - Nothing comes out at first. An administrator chooses the types of record, and their
//!   columns: see [`exposure`].
//! - They also prepare views: some records of a type, and some columns. See [`views`].
//! - A program reads what was chosen, and what its access profile and its owner may see.
//! - The same tables are views of the database, for the tools that speak SQL: see
//!   [`sql_views`].
//! - They can also have the same data sent to Snowflake each night: see [`snowflake`].
//! - The tables are flat, and linked by identifiers: the program does the rest. They are made
//!   from what each module tells of its records: see [`tables`].

mod choosing;
mod description;
mod exposure;
mod filter;
mod links;
mod objects;
mod options;
mod preparing;
mod reading;
mod reason;
mod refused;
mod serving;
mod snowflake;
mod sql_views;
mod tables;
mod views;

use axum::Router;
use crm_kernel::auth::READ_FOR_REPORTS;
use crm_kernel::events::{BoxFuture, ObjectType};
use crm_kernel::structure::Block;
use crm_kernel::uses::{Setting, Usage};
use crm_kernel::{
    Db, Migration, Module, Permission, Result, SettingsState, SettingsTable, TenantTx, Whole,
};

pub use reason::Reason;
pub use snowflake::{keep_sending as keep_sending_to_snowflake, send_all as send_to_snowflake};

const EXPOSURE: &str = "data_exposure";
const EXPOSED: &str = "feed.exposed_objects";
const VIEW: &str = "report_view";
const VIEWS: &str = "feed.views";

pub struct Feed;

impl Module for Feed {
    fn name(&self) -> &'static str {
        "feed"
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &["schemas", "guards", "relations"]
    }

    fn migrations(&self) -> &'static [Migration] {
        &[
            Migration {
                version: 1,
                sql: include_str!("../migrations/0001_feed.sql"),
            },
            Migration {
                version: 2,
                sql: include_str!("../migrations/0002_views.sql"),
            },
        ]
    }

    fn permissions(&self) -> &'static [Permission] {
        &[READ_FOR_REPORTS]
    }

    fn objects(&self) -> &'static [ObjectType] {
        &objects::OBJECTS
    }

    fn settings(&self) -> &'static [SettingsTable] {
        const {
            &[
                SettingsTable::new(EXPOSED)
                    .named_by(&["object"])
                    .also_in_modules(|all| crm_schemas::rows_in_modules(all, EXPOSED, "object")),
                SettingsTable::new(VIEWS)
                    .named_by(&["key"])
                    .also_in_modules(|all| crm_schemas::rows_in_modules(all, VIEWS, "object")),
            ]
        }
    }

    fn take_away(&self, state: &mut SettingsState, whole: &Whole) {
        for table in [EXPOSED, VIEWS] {
            if let Some(rows) = state.get_mut(table) {
                rows.retain(|row| !row["object"].as_str().is_some_and(|name| whole.has(name)));
            }
        }
    }

    fn check_settings(&self, settings: &SettingsState, _: &[Block]) -> Result<()> {
        views::check_settings(settings)
    }

    fn unsound<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<Vec<Usage>>> {
        Box::pin(views::unsound(tx))
    }

    fn settle<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<()>> {
        Box::pin(sql_views::settle(tx))
    }

    fn work<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<bool>> {
        Box::pin(sql_views::work(tx))
    }

    fn uses<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        setting: &'a Setting<'a>,
    ) -> BoxFuture<'a, Result<Vec<Usage>>> {
        Box::pin(views::relying_on(tx, setting))
    }

    fn routes(&self) -> Router<Db> {
        choosing::routes()
            .merge(preparing::routes())
            .merge(snowflake::routes())
    }

    fn published(&self) -> Option<Router<Db>> {
        Some(serving::routes())
    }
}
