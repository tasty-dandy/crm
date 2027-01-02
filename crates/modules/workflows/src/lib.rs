//! Workflows: the steps that records go through, set by each tenant.
//!
//! - A workflow is a setting of a module: what starts it, its steps, and what leads
//!   from one to another, an event or a button. It is about one type of record,
//!   whichever module has it.
//! - Each change makes a new version. A record finishes on the one that it started
//!   with, which is kept aside as it was: see [`following`].
//! - The `urban-workflow` engine decides where a record goes, and stores nothing: see
//!   [`engine`].
//! - On entering a step or leaving it, actions are done, in order: each one calls a
//!   service of the CRM, with values that come from the settings, from the record or from
//!   what it leads to. See [`sources`] and [`acting`]. The workflow does them, whatever
//!   the rights of the person. All of them are done and the record advances, or none is.
//! - An outside service is called once all this is saved, and again if it does not answer:
//!   see [`calling`].
//! - A value can be a text with holes, or the one that a guard chooses: see
//!   [`composing`].
//! - A button can ask for fields of the record, which it fills in just before: see
//!   [`asking`].
//! - A step can wait for the records of the workflow: those that its actions made, and
//!   those that people added. See [`counting`]. It then goes on by a button, an event, or
//!   by itself.
//! - A step can expire: a record that stays there too long goes elsewhere by itself. See
//!   [`timing`].
//! - An event that the tenant made does not say which record follows a workflow: each start
//!   does. See [`origin`].
//! - Two ways out for a record that is stuck: someone with the right to do so has it go on
//!   without the condition, see [`forcing`], and an administrator has it follow the version
//!   of today, see [`moving`].
//! - An automation is another setting of a module, that the same engine moves: boxes that
//!   call services by themselves, whatever the answers. See [`automations`].
//! - Events have records start and advance a moment later, like all that reacts to
//!   them. A button does at once.

mod acting;
mod asking;
mod automations;
mod awaiting;
mod building;
mod building_words;
mod calling;
mod composing;
mod counting;
mod delay;
mod does;
mod drafting;
mod drawing;
mod during;
mod engine;
mod finding;
mod following;
mod forcing;
mod merging;
mod model;
mod moving;
mod objects;
mod origin;
mod person;
mod reason;
mod results;
mod routes;
mod sending;
mod sources;
mod starting;
mod stays;
mod store;
mod timing;
mod turns;
mod versions;
mod views;
mod wrongs;

use std::collections::HashMap;
use std::sync::Arc;

use axum::Router;
use crm_kernel::building::{Built, Form, Site};
use crm_kernel::culture::{Labels, Names};
use crm_kernel::deeds::{Asks, Deed, Done, Place};
use crm_kernel::elements::{self, Detail, Element, Kind, Row};
use crm_kernel::events::{
    BoxFuture, CalledOut, Coming, Due, Listener, ObjectType, Sent, Together, Told,
};
use crm_kernel::measures::Measure;
use crm_kernel::merging::{Holding, Merge, Moved, Question};
use crm_kernel::people::Person;
use crm_kernel::processes::Process;
use crm_kernel::records::Values;
use crm_kernel::screens::Supplied;
use crm_kernel::services::Caller;
use crm_kernel::structure::Block;
use crm_kernel::uses::{Following, Setting, Usage};
use crm_kernel::views::{Page, Part, Shows};
use crm_kernel::{
    Context, CopiedTable, Db, Error, Follower, Migration, Module, Permission, Result,
    SettingsState, SettingsTable, TenantTx, Tried, Whole,
};
use uuid::Uuid;

pub use reason::Reason;
pub use starting::{Starting, starting};

/// Kind of a workflow among the settings that others use.
pub const WORKFLOW: &str = "workflow";

const WORKFLOWS: &str = "workflows.workflows";
const VERSIONS: &str = "workflows.versions";
const INSTANCES: &str = "workflows.instances";
const AUTOMATION: &str = "automation";
const AUTOMATIONS: &str = "workflows.automations";
const FAILURES: &str = "workflows.failures";
const RECORDS: &str = "workflows.records";
const RUNS: &str = "workflows.runs";
const AUTOMATION_VERSIONS: &str = "workflows.automation_versions";
const REFUSALS: &str = "workflows.refusals";
const CALLS: &str = "workflows.calls";

/// Columns of what follows a record with the type of what it follows, and its id.
const TO: (&str, &str) = ("object", "record_id");

const NAMES: Names = Names::new(
    "Workflows",
    "Workflows",
    "Workflows",
    "Workflows",
    "Workflow",
);

/// On the page of a record of the program. The objects of the tenant have theirs.
const fn supplied(key: &'static str, screen: &'static str) -> Supplied {
    Supplied {
        key,
        names: NAMES,
        screen,
        read: None,
        aside: false,
        past: false,
        shows: Shows::Part,
        fields: None,
    }
}

/// What there is to call next, of two that were asked.
fn sooner(one: CalledOut, other: CalledOut) -> CalledOut {
    match (one, other) {
        (CalledOut::Within(one), CalledOut::Within(other)) => CalledOut::Within(one.min(other)),
        (CalledOut::Nothing, other) => other,
        (one, CalledOut::Nothing) => one,
        _ => CalledOut::One,
    }
}

pub struct Workflows;

impl Module for Workflows {
    fn name(&self) -> &'static str {
        "workflows"
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &["schemas", "guards", "presets", "services"]
    }

    fn migrations(&self) -> &'static [Migration] {
        &[
            Migration {
                version: 1,
                sql: include_str!("../migrations/0001_workflows.sql"),
            },
            Migration {
                version: 2,
                sql: include_str!("../migrations/0002_actions.sql"),
            },
            Migration {
                version: 3,
                sql: include_str!("../migrations/0003_records.sql"),
            },
            Migration {
                version: 4,
                sql: include_str!("../migrations/0004_calls.sql"),
            },
            // 5 is not used.
            Migration {
                version: 6,
                sql: include_str!("../migrations/0006_origins.sql"),
            },
            // 7 is not used.
            Migration {
                version: 8,
                sql: include_str!("../migrations/0008_automations.sql"),
            },
            Migration {
                version: 9,
                sql: include_str!("../migrations/0009_runs.sql"),
            },
            Migration {
                version: 10,
                sql: include_str!("../migrations/0010_coming.sql"),
            },
            Migration {
                version: 11,
                sql: include_str!("../migrations/0011_timers.sql"),
            },
            Migration {
                version: 12,
                sql: include_str!("../migrations/0012_timed_actions.sql"),
            },
            Migration {
                version: 13,
                sql: include_str!("../migrations/0013_places.sql"),
            },
            Migration {
                version: 14,
                sql: include_str!("../migrations/0014_person.sql"),
            },
            Migration {
                version: 15,
                sql: include_str!("../migrations/0015_turns.sql"),
            },
            Migration {
                version: 16,
                sql: include_str!("../migrations/0016_stays.sql"),
            },
            Migration {
                version: 17,
                sql: include_str!("../migrations/0017_results.sql"),
            },
        ]
    }

    fn permissions(&self) -> &'static [Permission] {
        &[forcing::FORCE]
    }

    fn objects(&self) -> &'static [ObjectType] {
        &objects::OBJECTS
    }

    fn followers(&self) -> &'static [Follower] {
        &[
            Follower {
                object: objects::INSTANCE,
                table: INSTANCES,
                to: &[TO],
            },
            Follower {
                object: objects::FAILURE,
                table: FAILURES,
                to: &[TO],
            },
            Follower {
                object: objects::RECORD,
                table: RECORDS,
                to: &[TO],
            },
            Follower {
                object: objects::CALL,
                table: CALLS,
                to: &[TO],
            },
            Follower {
                object: objects::RUN,
                table: RUNS,
                to: &[TO],
            },
            Follower {
                object: objects::REFUSAL,
                table: REFUSALS,
                to: &[TO],
            },
        ]
    }

    fn holdings(&self) -> &'static [Holding] {
        merging::HOLDINGS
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

    /// How a call went is saved even if the settings started to change while the service
    /// was answering: otherwise it would be made again.
    fn unlocked(&self) -> &'static [&'static str] {
        &[CALLS]
    }

    fn derived(&self) -> &'static [&'static str] {
        &[
            "workflows.timers",
            "workflows.turns",
            "workflows.waiting_calls",
            "workflows.passages",
            "workflows.progress",
            "workflows.results",
            "workflows.pending",
        ]
    }

    fn call_out<'a>(
        &'a self,
        db: &'a Db,
        caller: &'a Caller,
        ctx: &'a Context,
    ) -> BoxFuture<'a, Result<CalledOut>> {
        Box::pin(async {
            let ours = calling::call_next(db, caller, ctx).await?;
            if ours == CalledOut::One {
                return Ok(ours);
            }
            let theirs = automations::call_next(db, caller, ctx).await?;
            Ok(sooner(ours, theirs))
        })
    }

    fn forget<'a>(&'a self, tx: &'a mut TenantTx, person: &'a Person) -> BoxFuture<'a, Result<()>> {
        Box::pin(async {
            calling::forget(tx, person).await?;
            results::forget_person(tx, person).await?;
            automations::forget(tx, person).await
        })
    }

    /// One box of an automation at a time, then the records that are late at their step.
    fn work<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<bool>> {
        Box::pin(async { Ok(automations::go_on(tx).await? || stays::tell_late(tx).await?) })
    }

    fn measures<'a>(
        &'a self,
        tx: &'a mut TenantTx,
    ) -> BoxFuture<'a, Result<HashMap<String, Vec<Measure>>>> {
        Box::pin(stays::measures(tx))
    }

    /// The waits of the automations, and what the steps do by themselves.
    fn depart<'a>(&'a self, tx: &'a mut TenantTx, due: &'a Due) -> BoxFuture<'a, Result<bool>> {
        Box::pin(async { Ok(automations::wake(tx, due).await? || timing::wake(tx, due).await?) })
    }

    fn coming<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        planned: &'a [Coming],
    ) -> BoxFuture<'a, Result<Vec<Told>>> {
        Box::pin(async {
            let mut told = automations::coming(tx, planned).await?;
            told.extend(timing::coming(tx, planned).await?);
            Ok(told)
        })
    }

    fn process<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        name: &'a str,
    ) -> BoxFuture<'a, Result<Option<Process>>> {
        Box::pin(automations::process(tx, name))
    }

    fn supplied(&self) -> &'static [Supplied] {
        const {
            &[
                supplied("workflows.account", "account"),
                supplied("workflows.contact", "contact"),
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
                "workflows.account" | "workflows.contact" | "records.workflows" => {
                    views::part(tx, object, id, page).await.map(Some)
                }
                _ => Ok(None),
            }
        })
    }

    fn settings(&self) -> &'static [SettingsTable] {
        const {
            &[
                SettingsTable::new(WORKFLOWS)
                    .named_by(&["module", "key"])
                    .in_modules(|all| crm_schemas::rows_told(all, WORKFLOWS, "module")),
                SettingsTable::new(AUTOMATIONS)
                    .named_by(&["module", "key"])
                    .in_modules(|all| crm_schemas::rows_told(all, AUTOMATIONS, "module")),
            ]
        }
    }

    fn upgrade_settings(&self, state: &mut SettingsState) {
        store::upgrade(state);
    }

    fn take_away(&self, state: &mut SettingsState, whole: &Whole) {
        store::take_away(state, whole);
    }

    fn check_settings(&self, settings: &SettingsState, _: &[Block]) -> Result<()> {
        store::check_settings(settings)
    }

    fn check_held<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        before: &'a SettingsState,
        after: &'a SettingsState,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(following::check_held(tx, before, after))
    }

    fn restructure(&self, before: &SettingsState, after: &SettingsState) -> Vec<String> {
        following::restructure(before, after)
    }

    fn followed(&self, before: &SettingsState, after: &SettingsState) -> Vec<Tried> {
        following::given_up(before, after)
    }

    /// The records of a copy stay where they are. No version says anything of them. The
    /// calls stay behind: what waits in the production is not for a copy to send. So do the
    /// automations: what one has done was done there, and none goes on here.
    fn copied(&self, _: &SettingsState) -> Vec<CopiedTable> {
        vec![
            CopiedTable::new(VERSIONS),
            CopiedTable::new(INSTANCES).following(TO.0, TO.1),
            CopiedTable::new(FAILURES).following(TO.0, TO.1),
            CopiedTable::new(RECORDS).following(TO.0, TO.1),
            CopiedTable::new(REFUSALS).following(TO.0, TO.1),
        ]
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

    fn following<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        setting: &'a Setting<'a>,
    ) -> BoxFuture<'a, Result<Vec<Following>>> {
        Box::pin(async move {
            if setting.kind != crm_guards::GUARD {
                return Ok(Vec::new());
            }
            let all = following::with_guard(tx, setting.key).await?;
            Ok(all.into_iter().map(Following::from).collect())
        })
    }

    fn deeds<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        place: &'a Place,
    ) -> BoxFuture<'a, Result<Vec<Deed>>> {
        Box::pin(does::at(tx, place))
    }

    fn deed_asks<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        place: &'a Place,
        key: &'a str,
        _: &'a Values,
    ) -> BoxFuture<'a, Result<Option<Asks>>> {
        Box::pin(does::asks(tx, place, key))
    }

    fn act<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        place: &'a Place,
        key: &'a str,
        values: &'a Values,
    ) -> BoxFuture<'a, Result<Option<Done>>> {
        Box::pin(does::act(tx, place, key, values))
    }

    fn awaits<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        from: (&'a str, Uuid),
        events: &'a [String],
    ) -> BoxFuture<'a, Result<HashMap<String, bool>>> {
        Box::pin(awaiting::awaits(tx, from, events))
    }

    fn check_sending<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        sent: &'a Sent,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(awaiting::check(tx, sent))
    }

    /// The workflows always take their turn on a record before they change it.
    fn hold<'a>(&'a self, tx: &'a mut TenantTx, id: Uuid) -> BoxFuture<'a, Result<()>> {
        Box::pin(following::lock(tx, id))
    }

    fn deed_gone<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        place: &'a Place,
        key: &'a str,
    ) -> BoxFuture<'a, Result<Option<Error>>> {
        Box::pin(does::gone(tx, place, key))
    }

    fn told_together<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        record: Uuid,
    ) -> BoxFuture<'a, Result<Vec<Together>>> {
        Box::pin(following::told_together(tx, record))
    }

    fn listeners(&self) -> Vec<Arc<dyn Listener>> {
        following::listeners()
    }

    fn elements<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<Vec<Element>>> {
        Box::pin(async {
            let row = Row {
                archived_at: "coalesce(schemas.archived_at('m_' || module || '.'),
                                       schemas.archived_at(object))",
                ..elements::IN_A_MODULE
            };
            let mut all = elements::rows(tx, Kind::Workflow, WORKFLOWS, row).await?;
            all.extend(elements::rows(tx, Kind::Automation, AUTOMATIONS, row).await?);
            Ok(all)
        })
    }

    fn inner_element<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        id: Uuid,
    ) -> BoxFuture<'a, Result<Option<Element>>> {
        Box::pin(async move {
            match building::element(tx, id).await? {
                None => automations::element(tx, id).await,
                found => Ok(found),
            }
        })
    }

    fn element<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        element: &'a Element,
    ) -> BoxFuture<'a, Result<Option<Detail>>> {
        Box::pin(async move {
            match building::detail(tx, element).await? {
                None => automations::detail(tx, element).await,
                found => Ok(found),
            }
        })
    }

    fn build_deeds<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        site: &'a Site,
    ) -> BoxFuture<'a, Result<Vec<Deed>>> {
        Box::pin(async move {
            let mut all = building::deeds(tx, site).await?;
            all.extend(automations::deeds(tx, site).await?);
            Ok(all)
        })
    }

    fn build_form<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        site: &'a Site,
        key: &'a str,
        given: &'a Values,
    ) -> BoxFuture<'a, Result<Option<Form>>> {
        Box::pin(async move {
            match building::form(tx, site, (key, given)).await? {
                None => automations::form(tx, site, (key, given)).await,
                found => Ok(found),
            }
        })
    }

    fn build_confirmation<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        site: &'a Site,
        key: &'a str,
    ) -> BoxFuture<'a, Result<Option<Labels>>> {
        Box::pin(async move {
            match building::confirmation(tx, site, key).await? {
                None => automations::confirmation(tx, site, key).await,
                found => Ok(found),
            }
        })
    }

    fn build<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        site: &'a Site,
        key: &'a str,
        values: &'a Values,
    ) -> BoxFuture<'a, Result<Option<Built>>> {
        Box::pin(async move {
            match building::build(tx, site, (key, values)).await? {
                None => automations::build(tx, site, (key, values)).await,
                found => Ok(found),
            }
        })
    }

    fn routes(&self) -> Router<Db> {
        routes::routes().merge(automations::routes())
    }
}
