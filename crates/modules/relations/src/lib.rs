//! Relations: what links two records of any objects, without any change to the structure of
//! the database.
//!
//! - A type of relation is a setting of a module: the two objects, a name each way, how many
//!   there can be on each side, what it asks of the records, and the object that tells more
//!   of each relation, if any. See [`model`].
//! - It is the only setting that changes in the production too, at once. A version keeps
//!   those that it knows nothing of. See [`SettingsTable::live`].
//! - All the relations are in one table, whatever their type. The database keeps to « only
//!   one », even for two people at the same time. See [`relating`].
//! - Nothing is copied from a record to another.

mod asked;
mod deeds;
mod merging;
mod model;
mod objects;
mod reason;
mod relating;
mod routes;
mod store;
mod views;

use axum::Router;
use crm_kernel::culture::Names;
use crm_kernel::deeds::{Asks, Deed, Done, Place};
use crm_kernel::elements::{self, Element, Kind, Row};
use crm_kernel::events::{BoxFuture, ObjectType};
use crm_kernel::merging::{Holding, Merge, Moved, Question};
use crm_kernel::records::Values;
use crm_kernel::screens::Supplied;
use crm_kernel::structure::Block;
use crm_kernel::uses::{Setting, Usage};
use crm_kernel::views::{Page, Part, Shows};
use crm_kernel::{
    CopiedTable, Correction, Db, Emptied, Follower, Migration, Module, Permission, Removal, Result,
    SettingsState, SettingsTable, TenantTx, Whole, quoted,
};
use uuid::Uuid;

pub use model::Type;
pub use reason::Reason;
pub use store::all as types;

const TYPE: &str = "relation_type";
const TYPES: &str = "relations.types";
const RELATION: &str = "relation";
const RELATIONS: &str = "relations.relations";

/// To set the types, in the production too.
pub const SET_TYPES: Permission = Permission::new("relations.write");

const NAMES: Names = Names::new(
    "Liaisons",
    "Relations",
    "Relaciones",
    "Beziehungen",
    "Relazioni",
);

/// Columns of a relation with the type of each of its records, and its id.
const SOURCE: (&str, &str) = ("source_object", "source_id");
const TARGET: (&str, &str) = ("target_object", "target_id");
const MIDDLE: (&str, &str) = ("middle_object", "middle_id");

/// On the page of a record of the program. The objects of the tenant have theirs.
const fn supplied(key: &'static str, screen: &'static str) -> Supplied {
    Supplied {
        key,
        names: NAMES,
        screen,
        read: None,
        aside: false,
        past: true,
        shows: Shows::Part,
        fields: None,
    }
}

pub struct Relations;

impl Module for Relations {
    fn name(&self) -> &'static str {
        "relations"
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &["schemas", "guards"]
    }

    fn migrations(&self) -> &'static [Migration] {
        &[Migration {
            version: 1,
            sql: include_str!("../migrations/0001_relations.sql"),
        }]
    }

    fn permissions(&self) -> &'static [Permission] {
        &[SET_TYPES]
    }

    fn objects(&self) -> &'static [ObjectType] {
        &objects::OBJECTS
    }

    fn followers(&self) -> &'static [Follower] {
        &[Follower {
            object: RELATION,
            table: RELATIONS,
            to: &[SOURCE, TARGET],
        }]
    }

    fn holdings(&self) -> &'static [Holding] {
        const {
            &[
                Holding::follows(RELATIONS, SOURCE.1),
                Holding::follows(RELATIONS, TARGET.1),
                Holding::follows(RELATIONS, MIDDLE.1),
            ]
        }
    }

    fn merge_questions<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        merge: &'a Merge<'a>,
    ) -> BoxFuture<'a, Result<Vec<Question>>> {
        Box::pin(merging::questions(tx, merge))
    }

    fn merge<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        merge: &'a Merge<'a>,
    ) -> BoxFuture<'a, Result<Vec<Moved>>> {
        Box::pin(merging::merge(tx, merge))
    }

    fn hidden_followers<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        record: Uuid,
    ) -> BoxFuture<'a, Result<Vec<Uuid>>> {
        Box::pin(relating::hidden(tx, record))
    }

    fn supplied(&self) -> &'static [Supplied] {
        const {
            &[
                supplied("relations.account", "account"),
                supplied("relations.contact", "contact"),
            ]
        }
    }

    fn part<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        key: &'a str,
        object: &'a str,
        id: Uuid,
        page: Page,
    ) -> BoxFuture<'a, Result<Option<Part>>> {
        Box::pin(async move {
            match key {
                "relations.account" | "relations.contact" | "records.relations" => {
                    views::part(tx, object, id, page).await.map(Some)
                }
                _ => Ok(None),
            }
        })
    }

    fn settings(&self) -> &'static [SettingsTable] {
        const {
            &[SettingsTable::new(TYPES)
                .named_by(&["module", "key"])
                .in_modules(|all| crm_schemas::rows_told(all, TYPES, "module"))
                .live()]
        }
    }

    fn take_away(&self, state: &mut SettingsState, whole: &Whole) {
        store::take_away(state, whole);
    }

    fn check_settings(&self, settings: &SettingsState, _: &[Block]) -> Result<()> {
        store::check_settings(settings)
    }

    fn restructure(&self, before: &SettingsState, after: &SettingsState) -> Vec<String> {
        store::restructure(before, after)
    }

    fn removals(&self, before: &SettingsState, after: &SettingsState) -> Vec<Removal> {
        store::removals(before, after)
    }

    fn lost_with(&self, before: &SettingsState, whole: &Whole) -> Vec<(Emptied, String)> {
        store::lost_with(before, whole)
    }

    fn corrections(&self, before: &SettingsState, after: &SettingsState) -> Vec<Correction> {
        store::corrections(before, after)
    }

    /// Only those of the types that the copy has, whose records are all there.
    fn copied(&self, settings: &SettingsState) -> Vec<CopiedTable> {
        let types = settings.get(TYPES).into_iter().flatten();
        let ids: Vec<_> = types
            .filter_map(|row| row["id"].as_str())
            .map(quoted)
            .collect();
        let condition = match ids.is_empty() {
            true => "false".to_owned(),
            false => format!("{RELATIONS}.type_id IN ({})", ids.join(", ")),
        };
        let table = CopiedTable::new(RELATIONS).only(condition);
        let sides = [SOURCE, TARGET, MIDDLE].into_iter();
        vec![sides.fold(table, |table, (object, id)| table.following(object, id))]
    }

    fn unsound<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<Vec<Usage>>> {
        Box::pin(store::unsound(tx))
    }

    fn uses<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        setting: &'a Setting<'a>,
    ) -> BoxFuture<'a, Result<Vec<Usage>>> {
        Box::pin(store::relying_on(tx, setting))
    }

    fn deeds<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        place: &'a Place,
    ) -> BoxFuture<'a, Result<Vec<Deed>>> {
        Box::pin(deeds::at(tx, place))
    }

    fn deed_asks<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        place: &'a Place,
        key: &'a str,
        given: &'a Values,
    ) -> BoxFuture<'a, Result<Option<Asks>>> {
        Box::pin(deeds::asks(tx, place, key, given))
    }

    fn act<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        place: &'a Place,
        key: &'a str,
        values: &'a Values,
    ) -> BoxFuture<'a, Result<Option<Done>>> {
        Box::pin(deeds::act(tx, place, key, values))
    }

    fn elements<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<Vec<Element>>> {
        let row = Row {
            archived_at: "coalesce(archived_at, schemas.archived_at('m_' || module || '.'),
                                   schemas.archived_at(source), schemas.archived_at(target),
                                   schemas.archived_at(middle))",
            ..elements::IN_A_MODULE
        };
        Box::pin(elements::rows(tx, Kind::RelationType, TYPES, row))
    }

    fn routes(&self) -> Router<Db> {
        routes::routes()
    }
}
