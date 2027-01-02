//! Shared foundation: tenants, authentication, database access, events, and
//! the contract every functional module implements to plug into the system.

pub mod actions;
pub mod acts;
mod assignment;
pub mod auth;
pub mod backups;
pub mod building;
pub mod conditions;
mod connections;
pub mod countries;
pub mod culture;
pub mod db;
pub mod deeds;
pub mod duplicates;
pub mod elements;
pub mod emails;
mod environments;
mod error;
pub mod events;
pub mod fields;
pub mod files;
pub mod history;
mod holidays;
pub mod http;
mod legal;
pub mod masks;
pub mod measures;
pub mod merging;
mod migrate;
mod module;
pub mod numbers;
mod outside;
mod own;
pub mod parameters;
pub mod people;
pub mod processes;
mod reason;
pub mod receivers;
pub mod records;
pub mod registries;
pub mod report_readers;
pub mod retention;
pub mod screens;
mod secrets;
pub mod services;
pub mod snowflake;
mod standard;
pub mod structure;
pub mod text;
pub mod timezone;
pub mod translation;
mod upgrades;
pub mod uses;
mod view_reads;
pub mod views;

pub use assignment::{
    Assignment, Charged, IN_CHARGE, Named, Naming, NamingPlace, check_in_charge, seen,
};
pub use auth::{Context, Permission, actor_name, program_name};
pub use db::{Db, TenantTx};
pub use environments::{
    Adjusted, Batch, CHANGE_SETTINGS, Code, CodeRight, CopiedTable, Correction, Delivered,
    DeliveredField, DeliveredWidget, Delivery, Emptied, Held, HeldRows, Kept, Mask, Removal, Sends,
    SettingAction, SettingChange, SettingsLock, SettingsState, SettingsTable, Tried, Whole,
    WidgetDelivery, batch, change_settings, check_batch, check_code, check_held, check_settings,
    come_back, describe_settings, finish_deletions, finish_updates, grant_permissions_again,
    keep_finishing_deletions, keep_finishing_updates, keep_sending_branches, module_with, quoted,
    read_production, revoke_permissions, send_branches, settings_lock, settings_now,
    settings_since, settings_without, start_batch,
};
pub use error::{Error, Result};
pub use migrate::Migration;
pub use module::{Module, Registry, RegistryError};
pub use own::{OwnObject, OwnPage, OwnPart, OwnRights, PREFIX as OWN_PREFIX};
pub use reason::Reason;
pub use secrets::{InvalidSecretKey, SecretKey};
pub use standard::Follower;
pub use upgrades::{TenantUpgrade, tenant_upgrades, upgrade_tenants};
pub use view_reads::{BrokenView, Loss, note as note_view_read};
