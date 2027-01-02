//! Schemas: custom data structures each tenant defines without any code.
//!
//! Each type of record has at most one schema per tenant, created with its
//! first property. A module that wants custom properties declares its [`Table`]
//! when the program is assembled, then reads, checks and writes their values
//! with the functions of [`Table`] and [`validate`]. Each property becomes a
//! column of the table of the module, or a table of its own if it can have
//! several values or is a group, in the database of that tenant only.
//! See `accounts` for an example.
//!
//! The lists of values that tenants change are here too, those of the modules
//! and those they make for their properties: see [`ValueList`]. So are the norms
//! that the values of a property have to respect: see `rules`. What each country
//! asks of the numbers of a company and of a postal code is in [`formats`]. The modules that
//! tenants make are in `modules`, and their objects in `own`: these have
//! properties like the others.

mod agreeing;
mod alike;
mod approvals;
mod asked;
mod building;
mod business;
mod calculated;
mod copying;
mod definition;
mod duplicate_routes;
mod duplicates;
mod elements;
mod event_building;
mod field_building;
mod field_lines;
pub mod formats;
mod forms;
mod formula;
mod formulas;
mod gathered;
mod gathered_building;
mod held;
mod keys;
mod layouts;
mod linked;
mod linked_routes;
mod links;
mod list_building;
mod lists;
mod masked;
mod menus;
mod merging;
mod mirrored;
mod model;
mod modules;
mod named;
mod norm_building;
mod norms;
mod number_routes;
mod numbers;
mod objects;
mod one;
mod own;
mod own_routes;
mod people;
mod personal;
mod reach;
mod reason;
mod reference;
mod reference_building;
mod reference_routes;
mod retention;
mod routes;
mod rows;
mod rules;
mod searchable;
mod sorting;
mod sources;
mod specializations;
mod store;
mod stored;
mod structure;
mod table;
mod table_building;
mod unseen;
mod values;
mod views;
mod whole_building;
mod wholes;
mod wholes_routes;

use axum::Router;
use crm_kernel::acts::{ARCHIVE, Act};
use crm_kernel::building::{Built, Form, Site};
use crm_kernel::culture::Labels;
use crm_kernel::deeds::{Asks, Deed, Done, Place};
use crm_kernel::duplicates::Duplicates;
use crm_kernel::elements::{Detail, Element};
use crm_kernel::events::{BoxFuture, CalledOut, ObjectType};
use crm_kernel::masks::MaskedColumn;
use crm_kernel::merging::{Holding, Merge, Moved};
use crm_kernel::numbers::Wanted;
use crm_kernel::people::Person;
use crm_kernel::records::Values;
use crm_kernel::retention::Sooner;
use crm_kernel::structure::Block;
use crm_kernel::uses::{Setting, Usage};
use crm_kernel::{
    Adjusted, Context, CopiedTable, Correction, Db, Delivery, Follower, Migration, Module, Naming,
    OwnObject, OwnPart, Permission, Removal, Result, SettingsState, SettingsTable, TenantTx, Whole,
};
use uuid::Uuid;

pub use agreeing::{check_confirmed, confirmed, naming, together};
pub use alike::{
    Candidate, Likeness, Look, Similar, SimilarRecord, candidates_of, likenesses, likenesses_of,
    looks_of, similar_of, written_alike,
};
pub use approvals::{
    Given, cancel_asked_by, cancel_record as cancel_changes, coming, just_asked, just_proposed,
};
pub use asked::{
    ActionForm, GENERAL, groups as asked_groups, key as asked_key, names as asked_names,
    texts as asked_texts,
};
pub use building::{
    deed_of as module_deed, is_open as is_open_module, labels_told, texts as given_texts,
};
pub use business::{
    BusinessEvent, BusinessEventInput, HEARD, RECORDS, REQUIRING, SENT, Sending,
    all as business_events, depart, event_in, event_with_fields, events_in, key_of, listening_to,
    send, send_as,
};
pub use definition::{Definition, MAX_TEXT};
pub use duplicates::{
    Creating, DuplicateRule, RULE as DUPLICATE_RULE, Same, Twin, compared_targets, created,
    refuse as refuse_duplicates, rules_of as all_duplicate_rules_of, same_as,
    sure_rules_of as duplicate_rules_of, twins_of,
};
pub use event_building::{NOBODY as NOBODY_LISTENS, USED_BY, fully_named, users as users_told};
pub use forms::{
    current, keep_writable, new_record, norms_of, property_key, record_fields, record_values,
    row_fields, schema_fields, specialization_key, usual,
};
pub use gathered::narrowed;
pub use held::{
    FileState, StoredFile, details as file_details, give as give_file, ids as file_ids,
    to_fill as file_field,
};
pub use keys::{of_object as object_key, of_value as value_key};
pub use linked::{
    Kind as LinkedKind, OWNER as LINKED_OWNER, OwnTable, ROW as LINKED_ROW, all as linked_tables,
    ever_linked_to, linked_to,
};
pub use links::{
    Asked as AskedRecords, CONDITION as RECORD_CONDITION, LinkedRecord, leading_to,
    names as record_names, seen_of as records_seen,
};
pub use list_building::sorted as in_given_order;
pub use lists::{Listed, VALUES, ValueEvents, ValueList, WITHDRAWN_ON, listed, trees, value_keys};
pub use masked::{REVEAL, found_by_value, masked_keys, note as note_shown};
pub use menus::{ModuleAction, Told as ToldAction, lock_of};
pub use merging::{Same as SameRows, hand_over as hand_ticks_over, move_rows};
pub use mirrored::{MirroredField, keep_mirrored, make_mirrored, remove_mirrored};
pub use model::{Field, FieldFormat, FieldType, Schema, is_key};
pub use modules::{
    MODULES, Module as OwnModule, begin as begin_module, check_exists as check_module,
    enter as enter_module, every as every_module, lock as module_lock, names as module_names,
    needs_in, needs_of,
};
pub use named::{
    Asked as AskedPeople, ME, check_new as check_named, filters as people_asked, find as people,
    named as names_people, naming_all, offered as people_filters, still as still_named,
};
pub use norms::{NORM, check as check_norm, find as norms};
pub use numbers::{Numbering, NumberingInput};
pub use one::{Heirs, Leaving, asks as taking_over, hand_over, hold as hold_rows, leaving};
pub use own::{
    MAX_LENGTH as MAX_OBJECT_KEY, Own, add_text, all as own_objects, in_all_languages, lasting,
    module_of, rows_in_modules, tables,
};
pub use people::Said;
pub use personal::{NAMES as PERSONAL_NAMES, Personal};
pub use reach::{BASE, block_of, link, told as rows_told};
pub use reason::{ModuleUse, Reason};
pub use reference::{Original, delivered, same_values, take_back_rows};
pub use retention::{ever as own_ever, kept as kept_objects, supplied as supplied_personal};
pub use rows::{Doing, LINE, Line, Rows, edited, line_of, row_input, writable};
pub use rules::{Norm, date};
pub use searchable::{Sought, can_see_whole, sought};
pub use sorting::{by_field, calculated_sorts, order_by};
pub use sources::{HistoryQuery, history, history_page};
pub use specializations::{
    Specialization, Specializations, Whole as WholeSpecialization, active_in, edit_needs,
    given as specializations_given, read as specializations, read_all as specializations_of_rows,
    read_at as specializations_at, read_rows_at as specializations_of_rows_at,
    whole as whole_specializations,
};
pub use store::{fields_by_target, lock_structure, off_rule};
pub use stored::{Stored, StoredFields, StoredIn};
pub use table::{Inner, Table};
pub use unseen::rights_apart;
pub use values::{definition_of, is_empty, told, validate, values_of, values_with_masked};
pub use views::{
    columns, named_values, property_name, specialized_columns, specialized_values, tracked,
};
pub use wholes::{
    TableIn, archived, modules_in, object_in, objects_in, present, properties_in, tables_in,
};
pub use wholes_routes::hidden_tables;

/// Definitions are visible to every member: forms need them.
pub const WRITE: Permission = Permission::new("schemas.write");

/// To make modules, always in a copy: whoever has it also starts and ends
/// changing the settings there.
pub const CREATE_MODULES: Permission = Permission::needing("schemas.create_modules", WRITE);

pub struct Schemas {
    /// The tables that tenants can extend, in the order shown to people.
    pub tables: &'static [Table],
}

/// What makes a module of the tenant is told apart: see `reach`. The
/// norms are for all of them.
const SETTINGS: [SettingsTable; 13] = [
    SettingsTable::new(modules::MODULES)
        .named_by(&["key"])
        .in_modules(|settings| reach::told(settings, modules::MODULES, "key")),
    SettingsTable::new(own::OBJECTS)
        .named_by(&["module", "key"])
        .in_modules(|settings| reach::told(settings, own::OBJECTS, "module")),
    SettingsTable::new(linked::LINKED)
        .named_by(&["module", "object", "key"])
        .in_modules(|settings| reach::told(settings, linked::LINKED, "module")),
    // One key for the whole application, whatever the module.
    SettingsTable::new(business::EVENTS)
        .named_by(&["key"])
        .in_modules(|settings| reach::told(settings, business::EVENTS, "module")),
    SettingsTable::new("schemas.schemas").also_in_modules(reach::schemas_in),
    // The others come with the modules.
    SettingsTable::new(lists::LISTS)
        .named_by(&["key"])
        .only_rows("module IS NULL")
        .also_in_modules(|settings| reach::told(settings, lists::LISTS, "own_module")),
    SettingsTable::new(norms::NORMS).only_rows("module IS NULL"),
    SettingsTable::new("schemas.fields").also_in_modules(reach::fields_in),
    SettingsTable::of_lists(VALUES).also_in_modules(reach::values_in),
    // On the tables of the program, they are for everyone, like the fields there.
    SettingsTable::new(duplicates::RULES)
        .named_by(&["target", "key"])
        .also_in_modules(duplicates::in_modules),
    SettingsTable::new(personal::PERSONAL)
        .named_by(&["table_name", "key"])
        .also_in_modules(|settings| {
            own::rows_in_modules(settings, personal::PERSONAL, "table_name")
        }),
    SettingsTable::new(searchable::SEARCHABLE)
        .named_by(&["table_name", "key"])
        .also_in_modules(|settings| {
            own::rows_in_modules(settings, searchable::SEARCHABLE, "table_name")
        }),
    SettingsTable::new(reference::REFERENCE).in_modules(reach::references_in),
];

impl Module for Schemas {
    fn name(&self) -> &'static str {
        "schemas"
    }

    fn migrations(&self) -> &'static [Migration] {
        &[
            Migration {
                version: 1,
                sql: include_str!("../migrations/0001_schemas.sql"),
            },
            Migration {
                version: 2,
                sql: include_str!("../migrations/0002_deferrable.sql"),
            },
            Migration {
                version: 3,
                sql: include_str!("../migrations/0003_settings_lock.sql"),
            },
            Migration {
                version: 4,
                sql: include_str!("../migrations/0004_erased_values.sql"),
            },
            Migration {
                version: 5,
                sql: include_str!("../migrations/0005_lists_of_values.sql"),
            },
            Migration {
                version: 6,
                sql: include_str!("../migrations/0006_layouts.sql"),
            },
            Migration {
                version: 7,
                sql: include_str!("../migrations/0007_unlocked_layouts.sql"),
            },
            Migration {
                version: 8,
                sql: include_str!("../migrations/0008_norms.sql"),
            },
            Migration {
                version: 9,
                sql: include_str!("../migrations/0009_values_below.sql"),
            },
            Migration {
                version: 10,
                sql: include_str!("../migrations/0010_modules.sql"),
            },
            Migration {
                version: 11,
                sql: include_str!("../migrations/0011_objects.sql"),
            },
            Migration {
                version: 12,
                sql: include_str!("../migrations/0012_reference.sql"),
            },
            Migration {
                version: 13,
                sql: include_str!("../migrations/0013_linked_tables.sql"),
            },
            Migration {
                version: 14,
                sql: include_str!("../migrations/0014_links.sql"),
            },
            Migration {
                version: 15,
                sql: include_str!("../migrations/0015_archived.sql"),
            },
            Migration {
                version: 16,
                sql: include_str!("../migrations/0016_withdrawn_values.sql"),
            },
            Migration {
                version: 17,
                sql: include_str!("../migrations/0017_link_guards.sql"),
            },
            Migration {
                version: 18,
                sql: include_str!("../migrations/0018_business_events.sql"),
            },
            Migration {
                version: 19,
                sql: include_str!("../migrations/0019_formats.sql"),
            },
            Migration {
                version: 20,
                sql: include_str!("../migrations/0020_personal.sql"),
            },
            Migration {
                version: 21,
                sql: include_str!("../migrations/0021_personal_fields.sql"),
            },
            Migration {
                version: 22,
                sql: include_str!("../migrations/0022_duplicate_rules.sql"),
            },
            Migration {
                version: 23,
                sql: include_str!("../migrations/0023_archived_at.sql"),
            },
            Migration {
                version: 24,
                sql: include_str!("../migrations/0024_specializations.sql"),
            },
            Migration {
                version: 25,
                sql: include_str!("../migrations/0025_masked_fields.sql"),
            },
            Migration {
                version: 26,
                sql: include_str!("../migrations/0026_approved_changes.sql"),
            },
            Migration {
                version: 27,
                sql: include_str!("../migrations/0027_named_people.sql"),
            },
            Migration {
                version: 28,
                sql: include_str!("../migrations/0028_files.sql"),
            },
            Migration {
                version: 29,
                sql: include_str!("../migrations/0029_alike.sql"),
            },
            Migration {
                version: 30,
                sql: include_str!("../migrations/0030_row_specializations.sql"),
            },
            Migration {
                version: 31,
                sql: include_str!("../migrations/0031_only_one.sql"),
            },
            Migration {
                version: 32,
                sql: include_str!("../migrations/0032_own_rights.sql"),
            },
            Migration {
                version: 33,
                sql: include_str!("../migrations/0033_calculated.sql"),
            },
            Migration {
                version: 34,
                sql: include_str!("../migrations/0034_event_roles.sql"),
            },
            Migration {
                version: 35,
                sql: include_str!("../migrations/0035_sources.sql"),
            },
            Migration {
                version: 36,
                sql: include_str!("../migrations/0036_gathered.sql"),
            },
            Migration {
                version: 37,
                sql: include_str!("../migrations/0037_searchable.sql"),
            },
            Migration {
                version: 38,
                sql: include_str!("../migrations/0038_values_for_reports.sql"),
            },
            Migration {
                version: 39,
                sql: include_str!("../migrations/0039_event_names.sql"),
            },
            Migration {
                version: 40,
                sql: include_str!("../migrations/0040_numbers.sql"),
            },
            Migration {
                version: 41,
                sql: include_str!("../migrations/0041_retention.sql"),
            },
        ]
    }

    fn permissions(&self) -> &'static [Permission] {
        &[WRITE, CREATE_MODULES]
    }

    fn batches(&self) -> &'static [Permission] {
        &[CREATE_MODULES]
    }

    fn objects(&self) -> &'static [ObjectType] {
        &objects::OBJECTS
    }

    fn own_objects<'a>(
        &'a self,
        tx: &'a mut TenantTx,
    ) -> BoxFuture<'a, Result<Vec<&'static OwnObject>>> {
        Box::pin(async {
            let own = own::all(tx).await?.into_iter();
            Ok(own.map(|own| &own.object).collect())
        })
    }

    fn own_parts<'a>(
        &'a self,
        tx: &'a mut TenantTx,
    ) -> BoxFuture<'a, Result<Vec<&'static OwnPart>>> {
        Box::pin(async {
            let own = linked::all(tx, self.tables).await?.into_iter();
            Ok(own.map(|own| &own.part).collect())
        })
    }

    fn followers(&self) -> &'static [Follower] {
        &[masked::FOLLOWER, approvals::FOLLOWER]
    }

    fn holdings(&self) -> &'static [Holding] {
        const {
            &[
                Holding::stays(
                    masked::TABLE,
                    linked::OWNER,
                    "it tells who saw a value of this record",
                ),
                Holding::stays(
                    approvals::TABLE,
                    linked::OWNER,
                    "it tells what was asked for it",
                ),
                Holding::stays(
                    "schemas.to_compute",
                    "record_id",
                    "the rows that lead elsewhere from now on are worked out on their own",
                ),
                Holding::stays(
                    reference::REFERENCE,
                    linked::OWNER,
                    "the module brings this one",
                ),
            ]
        }
    }

    fn merge<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        merge: &'a Merge<'a>,
    ) -> BoxFuture<'a, Result<Vec<Moved>>> {
        Box::pin(merging::merge(tx, self.tables, merge))
    }

    fn hidden_followers<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        record: Uuid,
    ) -> BoxFuture<'a, Result<Vec<Uuid>>> {
        Box::pin(unseen::followers(tx, record))
    }

    fn unseen<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<Vec<String>>> {
        Box::pin(unseen::tables(tx))
    }

    fn masked<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<Vec<MaskedColumn>>> {
        masked::columns(tx)
    }

    fn deeds<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        place: &'a Place,
    ) -> BoxFuture<'a, Result<Vec<Deed>>> {
        Box::pin(async {
            let mut all = masked::deeds(tx, place).await?;
            all.extend(approvals::deeds(tx, place).await?);
            Ok(all)
        })
    }

    fn deed_asks<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        place: &'a Place,
        key: &'a str,
        _: &'a Values,
    ) -> BoxFuture<'a, Result<Option<Asks>>> {
        Box::pin(async move {
            match masked::asks(tx, place, key).await? {
                None => approvals::asks(tx, place, key).await,
                asks => Ok(asks),
            }
        })
    }

    fn act<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        place: &'a Place,
        key: &'a str,
        values: &'a Values,
    ) -> BoxFuture<'a, Result<Option<Done>>> {
        Box::pin(async move {
            match masked::act(tx, place, key, values).await? {
                None => approvals::act(tx, self.tables, place, key, values).await,
                done => Ok(done),
            }
        })
    }

    /// What waits for a record goes when it is archived.
    fn check_act<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        act: &'a Act<'a>,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            match act.key {
                ARCHIVE => approvals::cancel_record(tx, act.object, act.record).await,
                _ => Ok(()),
            }
        })
    }

    fn work<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<bool>> {
        Box::pin(async {
            match approvals::tidy(tx).await? {
                true => Ok(true),
                false => calculated::work(tx).await,
            }
        })
    }

    fn number<'a>(
        &'a self,
        db: &'a Db,
        ctx: &'a Context,
        wanted: &'a mut Wanted,
    ) -> BoxFuture<'a, Result<Option<String>>> {
        Box::pin(numbers::number(db, ctx, wanted))
    }

    fn go_on<'a>(&'a self, db: &'a Db, ctx: &'a Context) -> BoxFuture<'a, Result<CalledOut>> {
        Box::pin(numbers::go_on(db, ctx))
    }

    fn settle<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<()>> {
        Box::pin(calculated::after(tx))
    }

    fn settings(&self) -> &'static [SettingsTable] {
        &SETTINGS
    }

    fn upgrade_settings(&self, state: &mut SettingsState) {
        structure::upgrade(self.tables, state);
        // They were settings, for a short while.
        state.remove(layouts::LAYOUTS);
    }

    fn unlocked(&self) -> &'static [&'static str] {
        &[layouts::LAYOUTS]
    }

    /// A copy starts with the diagrams as people know them, and with some records
    /// of the objects that the tenant made.
    fn copied(&self, settings: &SettingsState) -> Vec<CopiedTable> {
        // What is archived has no record there.
        let settings = &wholes::present(settings);
        let objects = own::objects(self.tables, settings);
        let mut tables = own::copied(settings, &objects);
        tables.extend(linked::copied(settings, &objects));
        tables.push(CopiedTable::new(layouts::LAYOUTS));
        // The records keep their numbers there: the next ones come after.
        tables.push(CopiedTable::new(numbers::COUNTERS));
        tables
    }

    /// Through the fields that the tenant added to the tables of the program.
    fn copied_links(&self, settings: &SettingsState) -> Vec<CopiedTable> {
        let settings = &wholes::present(settings);
        let objects = own::objects(self.tables, settings);
        let tables = self.tables.iter().map(|table| {
            let rows = CopiedTable::new(table.name);
            let rows = match &table.owner {
                Some(owner) => rows.part_of(owner.key, table.object),
                None => rows,
            };
            (
                table.with_links(rows, settings, &objects),
                table.inner_links(settings, &objects),
            )
        });
        let tables = tables.flat_map(|(table, inner)| std::iter::once(table).chain(inner));
        tables.collect()
    }

    /// Each property of a table is one of its columns, or a table of its own. Once
    /// they are there, the reference data can be.
    fn restructure(&self, before: &SettingsState, after: &SettingsState) -> Vec<String> {
        let mut all = structure::restructure(self.tables, before, after);
        all.extend(reference::deliver_version(before, after));
        all.extend(linked::followed(self.tables, before, after));
        all
    }

    fn deliveries<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        before: &'a SettingsState,
        after: &'a SettingsState,
    ) -> BoxFuture<'a, Result<Vec<Delivery>>> {
        Box::pin(reference::deliveries(tx, before, after))
    }

    fn corrections(&self, before: &SettingsState, after: &SettingsState) -> Vec<Correction> {
        structure::corrections(self.tables, before, after)
    }

    fn derived(&self) -> &'static [&'static str] {
        // The first ones are made again from the records: see `Watch`. Then what waits for
        // someone to accept it, that no history and no copy tells. The last ones only say how
        // far the calculated fields are.
        &[
            "schemas.compared",
            "schemas.alike_rules",
            "schemas.alike",
            "schemas.proposed_values",
            "schemas.computed",
            "schemas.calculation",
            "schemas.to_compute",
            // And the numbers kept for the records that have none yet. How far each counter
            // is goes into the copies, but nobody is told of each step.
            "schemas.kept_numbers",
            numbers::COUNTERS,
        ]
    }

    fn duplicates<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        before: &'a SettingsState,
        after: &'a SettingsState,
    ) -> BoxFuture<'a, Result<Vec<(Uuid, Duplicates)>>> {
        Box::pin(async {
            let mut all = duplicates::between(tx, self.tables, before, after).await?;
            all.extend(numbers::refused_by(tx, self.tables, before, after).await?);
            Ok(all)
        })
    }

    fn adjusted<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        before: &'a SettingsState,
        after: &'a SettingsState,
    ) -> BoxFuture<'a, Result<Vec<(Uuid, Adjusted)>>> {
        Box::pin(async {
            let mut all = one::between(tx, self.tables, before, after).await?;
            all.extend(numbers::between(tx, self.tables, before, after).await?);
            Ok(all)
        })
    }

    fn sooner<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        before: &'a SettingsState,
        after: &'a SettingsState,
    ) -> BoxFuture<'a, Result<Vec<Sooner>>> {
        Box::pin(retention::sooner(tx, before, after))
    }

    fn ask<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<()>> {
        Box::pin(alike::ask(tx, self.tables))
    }

    fn check_settings(&self, settings: &SettingsState, blocks: &[Block]) -> Result<()> {
        modules::check(self.tables, settings, blocks)?;
        duplicates::check(self.tables, settings)?;
        retention::check(settings)?;
        business::check(settings)
    }

    fn uses<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        setting: &'a Setting<'a>,
    ) -> BoxFuture<'a, Result<Vec<Usage>>> {
        Box::pin(async {
            let mut uses = links::relying_on(tx, setting).await?;
            uses.extend(duplicates::relying_on(tx, setting).await?);
            uses.extend(retention::relying_on(tx, setting).await?);
            uses.extend(store::relying_on(tx, setting).await?);
            uses.extend(calculated::relying_on(tx, setting).await?);
            Ok(uses)
        })
    }

    fn naming<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<Vec<Naming>>> {
        Box::pin(named::naming(tx, self.tables))
    }

    fn unsound<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<Vec<Usage>>> {
        Box::pin(async {
            let mut all = links::unsound(tx).await?;
            all.extend(calculated::unsound(tx).await?);
            Ok(all)
        })
    }

    fn take_away(&self, state: &mut SettingsState, whole: &Whole) {
        wholes::take_away(state, whole);
    }

    fn former_objects<'a>(
        &'a self,
        tx: &'a mut TenantTx,
    ) -> BoxFuture<'a, Result<Vec<&'static ObjectType>>> {
        Box::pin(own::former(tx))
    }

    fn forget<'a>(&'a self, tx: &'a mut TenantTx, person: &'a Person) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            approvals::forget(tx, person).await?;
            people::empty_events(tx, person).await
        })
    }

    fn removals(&self, before: &SettingsState, after: &SettingsState) -> Vec<Removal> {
        structure::removals(self.tables, before, after)
    }

    fn elements<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<Vec<Element>>> {
        Box::pin(elements::all(tx))
    }

    fn element<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        element: &'a Element,
    ) -> BoxFuture<'a, Result<Option<Detail>>> {
        Box::pin(elements::detail(tx, self.tables, element))
    }

    fn inner_element<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        id: Uuid,
    ) -> BoxFuture<'a, Result<Option<Element>>> {
        Box::pin(elements::inner(tx, self.tables, id))
    }

    fn build_deeds<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        site: &'a Site,
    ) -> BoxFuture<'a, Result<Vec<Deed>>> {
        Box::pin(building::deeds(tx, self.tables, site))
    }

    fn build_form<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        site: &'a Site,
        key: &'a str,
        given: &'a Values,
    ) -> BoxFuture<'a, Result<Option<Form>>> {
        Box::pin(building::form(tx, self.tables, site, key, given))
    }

    fn build_confirmation<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        site: &'a Site,
        key: &'a str,
    ) -> BoxFuture<'a, Result<Option<Labels>>> {
        Box::pin(building::confirmation(tx, self.tables, site, key))
    }

    fn build<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        site: &'a Site,
        key: &'a str,
        values: &'a Values,
    ) -> BoxFuture<'a, Result<Option<Built>>> {
        Box::pin(building::build(tx, self.tables, site, key, values))
    }

    fn routes(&self) -> Router<Db> {
        routes::routes(self.tables)
    }
}
