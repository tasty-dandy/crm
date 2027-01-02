use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::routing::get;
use axum::{Extension, Router, middleware};
use crm_scripts::Runner;
use sqlx::PgPool;
use uuid::Uuid;

use crate::Adjusted;
use crate::acts::Act;
use crate::auth::{self, Calls, Oidc, ReportTool};
use crate::building::{Ahead, Built, Came, Form, Site};
use crate::conditions::{Asked, Condition};
use crate::culture::Labels;
use crate::db::{Content, Folders, Programs, Sharing};
use crate::deeds::{Asks, Deed, Done, Place};
use crate::duplicates::Duplicates;
use crate::elements::{Detail, Element};
use crate::emails;
use crate::environments::Settings;
use crate::events::{
    BoxFuture, CalledOut, Catalogue, Change, Checked, Coming, Dispatcher, Due, Expected, Former,
    Known, Listener, MessagesTouched, ObjectType, Processing, Received, Sent, Together, Told,
};
use crate::masks::MaskedColumn;
use crate::measures::Measure;
use crate::merging::{Holding, Merge, Moved, Question};
use crate::retention::{self, Sooner, leaving::Kept};
use crate::{
    Assignment, BrokenView, Code, Context, CopiedTable, Correction, Db, Delivery, Emptied,
    Migration, Permission, Removal, SecretKey, SettingsState, SettingsTable, TenantTx, Tried,
    Whole, WidgetDelivery, countries, environments, events,
    http::Json,
    migrate, numbers,
    own::{self, OwnObject, OwnPage, OwnPart},
    people::{Anonymised, Person},
    processes::Process,
    records::{self, RecordType, Relation, Values},
    screens::{self, Screen, ScreenType, Supplied},
    services::Caller,
    standard::{self, Follower},
    structure::{self, Block, Structure},
    timezone::Located,
    uses::{Following, Setting, Usage},
    views::{self, Lines, Listing, Page, Part, Sheet},
};

/// A functional block of the system. A module owns the schema that bears its
/// name in the database of each tenant, and is served under `/api/<name>`.
///
/// To use another module, declare it in `dependencies` and call the public
/// functions of its crate. Never query its tables directly.
pub trait Module: Send + Sync {
    /// Unique name, made of lowercase letters and underscores.
    fn name(&self) -> &'static str;

    /// Names of the modules this one relies on.
    fn dependencies(&self) -> &'static [&'static str] {
        &[]
    }

    fn migrations(&self) -> &'static [Migration];

    /// Permissions that roles can grant, named `<module>.<action>`.
    fn permissions(&self) -> &'static [Permission] {
        &[]
    }

    /// Those of its permissions that also let someone start and end changing the
    /// settings of a copy. Nothing more: neither putting them in production, nor
    /// changing what the other permissions protect.
    fn batches(&self) -> &'static [Permission] {
        &[]
    }

    /// Which of its records have a member in charge.
    ///
    /// Those who work on all the records need nothing more: a migration of the
    /// module adds its permissions to the role that is `is_default`.
    fn assignments(&self) -> &'static [Assignment] {
        &[]
    }

    /// What its events are about, and all of them. No other module may use the
    /// same names.
    fn objects(&self) -> &'static [ObjectType] {
        &[]
    }

    /// The types of record that this tenant made: what its events are about, its
    /// permissions, its page and who is in charge are told with each one.
    fn own_objects<'a>(
        &'a self,
        tx: &'a mut TenantTx,
    ) -> BoxFuture<'a, crate::Result<Vec<&'static OwnObject>>> {
        let _ = tx;
        Box::pin(async { Ok(Vec::new()) })
    }

    /// The tables that this tenant linked to types of record: theirs, or those of
    /// the program.
    fn own_parts<'a>(
        &'a self,
        tx: &'a mut TenantTx,
    ) -> BoxFuture<'a, crate::Result<Vec<&'static OwnPart>>> {
        let _ = tx;
        Box::pin(async { Ok(Vec::new()) })
    }

    /// The pages that this tenant made.
    fn own_pages<'a>(
        &'a self,
        tx: &'a mut TenantTx,
    ) -> BoxFuture<'a, crate::Result<Vec<&'static OwnPage>>> {
        let _ = tx;
        Box::pin(async { Ok(Vec::new()) })
    }

    /// How its objects are shown to those who add fields to them. The place of
    /// each table of records there tells the standard it follows: an object, or
    /// a table linked to one.
    fn structure(&self) -> Option<Structure> {
        None
    }

    /// The ways between records that go through its tables, whatever the modules
    /// of these records. The only place where they are told: whatever needs to
    /// follow one finds it here.
    fn relations(&self) -> &'static [Relation] {
        &[]
    }

    /// Adds a record of this type, or changes the one with this id, for whoever works
    /// with any type of record: see [`records::create`]. Gives its id. `None` from the
    /// modules that do not have this type.
    fn write_record<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        object: &'a str,
        id: Option<Uuid>,
        values: &'a Values,
    ) -> BoxFuture<'a, crate::Result<Option<Uuid>>> {
        let _ = (tx, object, id, values);
        Box::pin(async { Ok(None) })
    }

    /// Archives a record of this type, or restores it: see [`records::set_archived`]. Gives
    /// whether it is of this module.
    fn archive_record<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        object: &'a str,
        id: Uuid,
        archived: bool,
    ) -> BoxFuture<'a, crate::Result<bool>> {
        let _ = (tx, object, id, archived);
        Box::pin(async { Ok(false) })
    }

    /// Whether nothing can be done any more with this record of its own.
    fn is_closed<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        object: &'a str,
        id: Uuid,
    ) -> BoxFuture<'a, crate::Result<bool>> {
        let _ = (tx, object, id);
        Box::pin(async { Ok(false) })
    }

    /// What can be done there that only this module knows, in the order shown: see
    /// [`crate::deeds`].
    fn deeds<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        place: &'a Place,
    ) -> BoxFuture<'a, crate::Result<Vec<Deed>>> {
        let _ = (tx, place);
        Box::pin(async { Ok(Vec::new()) })
    }

    /// What one of its deeds needs. `None` for those of the others.
    fn deed_asks<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        place: &'a Place,
        key: &'a str,
        given: &'a Values,
    ) -> BoxFuture<'a, crate::Result<Option<Asks>>> {
        let _ = (tx, place, key, given);
        Box::pin(async { Ok(None) })
    }

    /// Does one of its deeds. `None` for those of the others.
    fn act<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        place: &'a Place,
        key: &'a str,
        values: &'a Values,
    ) -> BoxFuture<'a, crate::Result<Option<Done>>> {
        let _ = (tx, place, key, values);
        Box::pin(async { Ok(None) })
    }

    /// Refuses what is about to be done to a record, whoever asks for it: see
    /// [`crate::acts`].
    fn check_act<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        act: &'a Act<'a>,
    ) -> BoxFuture<'a, crate::Result<()>> {
        let _ = (tx, act);
        Box::pin(async { Ok(()) })
    }

    /// Key and name of what it lets people do to any record of this type, besides changing
    /// it, archiving it and restoring it: its buttons. It tells each one to
    /// [`crate::acts::check`].
    fn acts<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        object: &'a str,
    ) -> BoxFuture<'a, crate::Result<Vec<(String, Labels)>>> {
        let _ = (tx, object);
        Box::pin(async { Ok(Vec::new()) })
    }

    /// Keeps the others from changing what it has on a record, until the end of the
    /// transaction.
    fn hold<'a>(&'a self, tx: &'a mut TenantTx, id: Uuid) -> BoxFuture<'a, crate::Result<()>> {
        let _ = (tx, id);
        Box::pin(async { Ok(()) })
    }

    /// Why one of its deeds is not there any more. `None` if it says nothing of it.
    fn deed_gone<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        place: &'a Place,
        key: &'a str,
    ) -> BoxFuture<'a, crate::Result<Option<crate::Error>>> {
        let _ = (tx, place, key);
        Box::pin(async { Ok(None) })
    }

    /// Every column where it has the id of a record, and what becomes of it when this record is
    /// merged into another: see [`crate::merging`].
    fn holdings(&self) -> &'static [Holding] {
        &[]
    }

    /// What has to be chosen before these records are merged, because only one of them can have
    /// it at the end. Nothing changes.
    fn merge_questions<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        merge: &'a Merge<'a>,
    ) -> BoxFuture<'a, crate::Result<Vec<Question>>> {
        let _ = (tx, merge);
        Box::pin(async { Ok(Vec::new()) })
    }

    /// Moves what it has about a record to the one that stays. Gives what people are told of it,
    /// those that they do not see included: only how many. Whoever calls this checked that it can
    /// be done, and undoes the transaction if it fails.
    fn merge<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        merge: &'a Merge<'a>,
    ) -> BoxFuture<'a, crate::Result<Vec<Moved>>> {
        let _ = (tx, merge);
        Box::pin(async { Ok(Vec::new()) })
    }

    /// Its tables of records that follow those of any type: see [`Follower`].
    fn followers(&self) -> &'static [Follower] {
        &[]
    }

    /// Those of its followers that the history of this record does not tell to whoever reads
    /// it: they are also about another record, that they do not see.
    fn hidden_followers<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        record: Uuid,
    ) -> BoxFuture<'a, crate::Result<Vec<Uuid>>> {
        let _ = (tx, record);
        Box::pin(async { Ok(Vec::new()) })
    }

    /// The events of this record that one of its followers tells with its own: what people
    /// did at once makes a single line of its history.
    fn told_together<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        record: Uuid,
    ) -> BoxFuture<'a, crate::Result<Vec<Together>>> {
        let _ = (tx, record);
        Box::pin(async { Ok(Vec::new()) })
    }

    /// Takes away, from what is told of some records, the changes that name another one that
    /// whoever reads them does not see.
    fn hide_changes<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        changes: &'a mut Vec<Change>,
    ) -> BoxFuture<'a, crate::Result<()>> {
        let _ = (tx, changes);
        Box::pin(async { Ok(()) })
    }

    /// The columns whose values it only tells in part: see [`crate::masks`]. Those that are
    /// gone too: the history still has their values.
    fn masked<'a>(
        &'a self,
        tx: &'a mut TenantTx,
    ) -> BoxFuture<'a, crate::Result<Vec<MaskedColumn>>> {
        let _ = tx;
        Box::pin(async { Ok(Vec::new()) })
    }

    /// Full names of the tables, past ones included, that whoever asks may know nothing of,
    /// although they see the record: see [`OwnPart::rights`](crate::OwnPart::rights).
    fn unseen<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, crate::Result<Vec<String>>> {
        let _ = tx;
        Box::pin(async { Ok(Vec::new()) })
    }

    /// Its screens that each tenant arranges.
    fn screens(&self) -> &'static [Screen] {
        &[]
    }

    /// The widgets that it supplies, for its screens or those of others.
    fn supplied(&self) -> &'static [Supplied] {
        &[]
    }

    /// Its types of record whose list every tenant has in its menu, in order. The
    /// others are there when the tenant puts them on a page.
    fn in_menu(&self) -> &'static [&'static str] {
        &[]
    }

    /// What it knows of the records of any type, by the name of this one: see
    /// [`crate::measures`].
    fn measures<'a>(
        &'a self,
        tx: &'a mut TenantTx,
    ) -> BoxFuture<'a, crate::Result<HashMap<String, Vec<Measure>>>> {
        let _ = tx;
        Box::pin(async { Ok(HashMap::new()) })
    }

    /// How the records of this type are listed: see [`crate::views`]. `None` from the
    /// modules that do not have this type, as for the three that follow.
    fn listing<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        object: &'a str,
    ) -> BoxFuture<'a, crate::Result<Option<Listing>>> {
        let _ = (tx, object);
        Box::pin(async { Ok(None) })
    }

    /// Some of them, among those that the person sees.
    fn lines<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        object: &'a str,
        asked: &'a views::Asked,
    ) -> BoxFuture<'a, crate::Result<Option<Lines>>> {
        let _ = (tx, object, asked);
        Box::pin(async { Ok(None) })
    }

    /// One of them. Not found if the person does not see it.
    fn sheet<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        object: &'a str,
        id: Uuid,
    ) -> BoxFuture<'a, crate::Result<Option<Sheet>>> {
        let _ = (tx, object, id);
        Box::pin(async { Ok(None) })
    }

    /// What one of its supplied widgets shows, those that say [`views::Shows::Part`],
    /// about a record that the person sees.
    fn part<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        key: &'a str,
        object: &'a str,
        id: Uuid,
        page: Page,
    ) -> BoxFuture<'a, crate::Result<Option<Part>>> {
        let _ = (tx, key, object, id, page);
        Box::pin(async { Ok(None) })
    }

    /// Among these events of the tenant, by key, those that it listens to when they come from
    /// this record, each with whether it waits for it now: see [`events::awaited`].
    fn awaits<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        from: (&'a str, Uuid),
        events: &'a [String],
    ) -> BoxFuture<'a, crate::Result<HashMap<String, bool>>> {
        let _ = (tx, from, events);
        Box::pin(async { Ok(HashMap::new()) })
    }

    /// Refuses an event of the tenant that it waits for, and would do nothing of: see
    /// [`events::check_sending`].
    fn check_sending<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        sent: &'a Sent,
    ) -> BoxFuture<'a, crate::Result<()>> {
        let _ = (tx, sent);
        Box::pin(async { Ok(()) })
    }

    /// What it brings to the modules of « Modules », those of the tenant and those of the
    /// program, archived ones included: see [`crate::elements`].
    fn elements<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, crate::Result<Vec<Element>>> {
        let _ = tx;
        Box::pin(async { Ok(Vec::new()) })
    }

    /// One of those that are inside others, by its id: see [`crate::elements::inner`].
    fn inner_element<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        id: Uuid,
    ) -> BoxFuture<'a, crate::Result<Option<Element>>> {
        let _ = (tx, id);
        Box::pin(async { Ok(None) })
    }

    /// What one of them has. `None` from the modules that did not tell it, and for a kind
    /// that has nothing more to tell.
    fn element<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        element: &'a Element,
    ) -> BoxFuture<'a, crate::Result<Option<Detail>>> {
        let _ = (tx, element);
        Box::pin(async { Ok(None) })
    }

    /// What a program can do there to build modules: see [`crate::building`].
    fn build_deeds<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        site: &'a Site,
    ) -> BoxFuture<'a, crate::Result<Vec<Deed>>> {
        let _ = (tx, site);
        Box::pin(async { Ok(Vec::new()) })
    }

    /// What one of these asks for. `None` for those of the others.
    fn build_form<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        site: &'a Site,
        key: &'a str,
        given: &'a Values,
    ) -> BoxFuture<'a, crate::Result<Option<Form>>> {
        let _ = (tx, site, key, given);
        Box::pin(async { Ok(None) })
    }

    /// What the screen asks before one of these, with what goes with it. It can try it: what
    /// was changed is always undone.
    fn build_confirmation<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        site: &'a Site,
        key: &'a str,
    ) -> BoxFuture<'a, crate::Result<Option<Labels>>> {
        let _ = (tx, site, key);
        Box::pin(async { Ok(None) })
    }

    /// Does one of these. `None` for those of the others.
    fn build<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        site: &'a Site,
        key: &'a str,
        values: &'a Values,
    ) -> BoxFuture<'a, crate::Result<Option<Built>>> {
        let _ = (tx, site, key, values);
        Box::pin(async { Ok(None) })
    }

    /// What one of these does before, with no transaction open. `None` for those of the others.
    fn build_ahead<'a>(&'a self, asked: Ahead<'a>) -> BoxFuture<'a, crate::Result<Option<Came>>> {
        let _ = asked;
        Box::pin(async { Ok(None) })
    }

    /// One of these is done for good.
    fn built<'a>(
        &'a self,
        db: &'a Db,
        ctx: &'a Context,
        site: &'a Site,
        key: &'a str,
    ) -> BoxFuture<'a, crate::Result<()>> {
        let _ = (db, ctx, site, key);
        Box::pin(async { Ok(()) })
    }

    /// What programs call, under `/api/v1`, and nothing else for them. Its contract is
    /// published: nothing is ever taken out of it.
    fn published(&self) -> Option<Router<Db>> {
        None
    }

    /// What tells this contract, that anyone reads, under `/api/v1` too.
    fn contract(&self) -> Option<Router<Db>> {
        None
    }

    /// What it has that relies on a setting of another module. That one is not
    /// deleted meanwhile.
    fn uses<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        setting: &'a Setting<'a>,
    ) -> BoxFuture<'a, crate::Result<Vec<Usage>>> {
        let _ = (tx, setting);
        Box::pin(async { Ok(Vec::new()) })
    }

    /// The services that it took from registries: see [`crate::registries`].
    fn packages<'a>(
        &'a self,
        tx: &'a mut TenantTx,
    ) -> BoxFuture<'a, crate::Result<Vec<crate::registries::PackageUse>>> {
        let _ = tx;
        Box::pin(async { Ok(Vec::new()) })
    }

    /// The records on their way that look at a setting of another module as it is now.
    fn following<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        setting: &'a Setting<'a>,
    ) -> BoxFuture<'a, crate::Result<Vec<Following>>> {
        let _ = (tx, setting);
        Box::pin(async { Ok(Vec::new()) })
    }

    /// The fields of the records that name members or teams, for when one of them goes away.
    fn naming<'a>(
        &'a self,
        tx: &'a mut TenantTx,
    ) -> BoxFuture<'a, crate::Result<Vec<crate::Naming>>> {
        let _ = tx;
        Box::pin(async { Ok(Vec::new()) })
    }

    /// The condition that it keeps under this key. `None` from the modules that
    /// keep none, and an error if this one does not go with what is asked.
    fn condition<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        asked: &'a Asked<'a>,
    ) -> BoxFuture<'a, crate::Result<Option<Condition>>> {
        let _ = (tx, asked);
        Box::pin(async { Ok(None) })
    }

    /// Keys and names of those that are about this type of record alone.
    fn conditions_about<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        object: &'a str,
    ) -> BoxFuture<'a, crate::Result<Vec<(String, Labels)>>> {
        let _ = (tx, object);
        Box::pin(async { Ok(Vec::new()) })
    }

    /// Its tables that hold settings: what a tenant tries apart, then puts in
    /// production. A table comes after those it refers to.
    ///
    /// Never records, people nor secrets: settings go to a git repository.
    /// A migration calls `kernel.guard_settings` for each one.
    fn settings(&self) -> &'static [SettingsTable] {
        &[]
    }

    /// Its tables that are written whatever is locked, by their full names: they
    /// only tell how something is shown, and nobody's work depends on them.
    /// They are neither settings nor records.
    fn unlocked(&self) -> &'static [&'static str] {
        &[]
    }

    /// Its tables that only keep what it works out from the settings and the records, by
    /// their full names: [`Module::work`] would make them again. The same goes for what
    /// waits to be called by [`Module::call_out`], that no copy may call too, and for the
    /// detail of what it does by itself, that only a page tells. They are never emptied by
    /// the kernel. Neither tracked, nor locked, and no event tells their changes. Nor are they copied,
    /// but for those that [`Module::copied`] names.
    fn derived(&self) -> &'static [&'static str] {
        &[]
    }

    /// Does a small part of what it still has to work out, and says whether there was
    /// any. Asked again until there is none, each time in a transaction of its own:
    /// whatever is stopped goes on later. Several programs can ask at the same time.
    ///
    /// Asked after each change, whatever it is: it must be quick to say no.
    fn work<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, crate::Result<bool>> {
        let _ = tx;
        Box::pin(async { Ok(false) })
    }

    /// Does a small part of what becomes of the messages received, for the module that has
    /// their services: judges them with the settings of now, then anonymises or erases
    /// those whose date has passed. Says whether there was any. Asked again until there is
    /// none, before anyone enters a database that comes from a backup.
    fn keep_messages<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, crate::Result<bool>> {
        let _ = tx;
        Box::pin(async { Ok(false) })
    }

    /// The messages received that such a change concerns: how long they are kept, or what
    /// is about people in them.
    fn touched_messages<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        before: &'a SettingsState,
        after: &'a SettingsState,
    ) -> BoxFuture<'a, crate::Result<MessagesTouched>> {
        let _ = (tx, before, after);
        Box::pin(async { Ok(MessagesTouched::default()) })
    }

    /// The records that such a change has leave sooner, as it shortens how long they are
    /// kept: see [`Module::kept`].
    fn sooner<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        before: &'a SettingsState,
        after: &'a SettingsState,
    ) -> BoxFuture<'a, crate::Result<Vec<Sooner>>> {
        let _ = (tx, before, after);
        Box::pin(async { Ok(Vec::new()) })
    }

    /// Calls one outside service that a transaction saved before asked for, and saves how
    /// it went. Asked again until there is none that is due. Several programs can ask at
    /// the same time, and any of them can stop at any time.
    ///
    /// No transaction is open while a site is waited for. Not asked while the settings are
    /// being replaced.
    fn call_out<'a>(
        &'a self,
        db: &'a Db,
        caller: &'a Caller,
        ctx: &'a Context,
    ) -> BoxFuture<'a, crate::Result<CalledOut>> {
        let _ = (db, caller, ctx);
        Box::pin(async { Ok(CalledOut::Nothing) })
    }

    /// The next number of a record for a field of this module, with no transaction open. None
    /// if the field is not one of its own. Counts what it tries: see [`numbers::MAX_TRIES`].
    fn number<'a>(
        &'a self,
        db: &'a Db,
        ctx: &'a Context,
        wanted: &'a mut numbers::Wanted,
    ) -> BoxFuture<'a, crate::Result<Option<String>>> {
        let _ = (db, ctx, wanted);
        Box::pin(async { Ok(None) })
    }

    /// Goes on with a long work that someone asked for and may have left, by small parts, and
    /// saves how far it is. Asked again until there is nothing left: between two parts, the
    /// other tenants have their turn. Several programs can ask at the same time, and any of
    /// them can stop at any time.
    ///
    /// Apart from the events and the messages, that never wait for it.
    fn go_on<'a>(
        &'a self,
        db: &'a Db,
        ctx: &'a Context,
    ) -> BoxFuture<'a, crate::Result<CalledOut>> {
        let _ = (db, ctx);
        Box::pin(async { Ok(CalledOut::Nothing) })
    }

    /// Its events that bring records by themselves, such as a file that someone imports: the
    /// history of each record tells which one it comes from.
    fn bringing(&self) -> &'static [&'static str] {
        &[]
    }

    /// Whether it does something with such messages of this service, among those that other
    /// programs send: it is then given each one that comes, with
    /// [`Module::receive_message`].
    fn expects<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        service: Uuid,
        message: &'a Known,
    ) -> BoxFuture<'a, crate::Result<bool>> {
        let _ = (tx, service, message);
        Box::pin(async { Ok(false) })
    }

    /// The same for all that it does something with, and what it does it to. Two messages of
    /// the same sender about the same identifier and the same object are done in order,
    /// whatever their methods.
    fn all_expected<'a>(
        &'a self,
        tx: &'a mut TenantTx,
    ) -> BoxFuture<'a, crate::Result<Vec<Expected>>> {
        let _ = tx;
        Box::pin(async { Ok(Vec::new()) })
    }

    /// A message that was in error, as its service would receive it with the settings of
    /// now. `None` if it has no such service. No transaction is open when it is called.
    fn check_again<'a>(
        &'a self,
        db: &'a Db,
        ctx: &'a Context,
        message: &'a Former,
    ) -> BoxFuture<'a, crate::Result<Option<Checked>>> {
        let _ = (db, ctx, message);
        Box::pin(async { Ok(None) })
    }

    /// Does what the tenant asked for with a message. They come one at a time, in the
    /// order that they were received.
    ///
    /// Whatever it does is saved with [`Received::done`], in the same transaction: a
    /// message is never done twice. None is open when it is called, and none is to be
    /// while a script runs.
    fn receive_message<'a>(
        &'a self,
        db: &'a Db,
        message: &'a Received,
    ) -> BoxFuture<'a, crate::Result<Processing>> {
        let _ = (db, message);
        Box::pin(async { Ok(Processing::Nothing) })
    }

    /// An event that one of its rules planned is due: it sends it with
    /// [`events::depart`], or says that it leaves another time, or never. The same for
    /// what waits since [`events::pause`]. Returns whether it is one of its own.
    fn depart<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        due: &'a Due,
    ) -> BoxFuture<'a, crate::Result<bool>> {
        let _ = (tx, due);
        Box::pin(async { Ok(false) })
    }

    /// Describes what it planned or paused, among all that will leave by itself, for those
    /// who look at what comes. Says nothing of what is not its own, nor of what it will let
    /// go by: nobody is shown these.
    fn coming<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        planned: &'a [Coming],
    ) -> BoxFuture<'a, crate::Result<Vec<Told>>> {
        let _ = (tx, planned);
        Box::pin(async { Ok(Vec::new()) })
    }

    /// What it can start under this full name: see [`crate::processes`].
    fn process<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        name: &'a str,
    ) -> BoxFuture<'a, crate::Result<Option<Process>>> {
        let _ = (tx, name);
        Box::pin(async { Ok(None) })
    }

    /// The types of record that are somewhere, with where to read it.
    fn located(&self) -> &'static [Located] {
        &[]
    }

    /// Gives the settings of a version, kept as they were then, the form that
    /// its migrations have given to those of the tenants since. Does nothing to
    /// those that have it already.
    fn upgrade_settings(&self, state: &mut SettingsState) {
        let _ = state;
    }

    /// Adds to the settings of a version what its migrations have given to every tenant
    /// since. `from`: its last migration when the version was made.
    fn complete_settings(&self, state: &mut SettingsState, from: i64) {
        let _ = (state, from);
    }

    /// Changes of the tables themselves that go with a change of settings, as
    /// SQL statements, then what becomes of the records that come with these.
    fn restructure(&self, before: &SettingsState, after: &SettingsState) -> Vec<String> {
        let _ = (before, after);
        Vec::new()
    }

    /// The settings that go away with such a change while records may still
    /// have them. Whoever applies it chooses what becomes of each one.
    fn removals(&self, before: &SettingsState, after: &SettingsState) -> Vec<Removal> {
        let _ = (before, after);
        Vec::new()
    }

    /// What the records of others lose with something that goes away as a whole: each table,
    /// with the query that counts its rows.
    fn lost_with(&self, before: &SettingsState, whole: &Whole) -> Vec<(Emptied, String)> {
        let _ = (before, whole);
        Vec::new()
    }

    /// What records follow as it was made by changes that a copy gives up. `before` has these
    /// changes. Not asked for a version: what started before it goes on as it was.
    fn followed(&self, before: &SettingsState, after: &SettingsState) -> Vec<Tried> {
        let _ = (before, after);
        Vec::new()
    }

    /// What such a change asks that the records do not allow yet. It is refused
    /// until someone corrects them.
    fn corrections(&self, before: &SettingsState, after: &SettingsState) -> Vec<Correction> {
        let _ = (before, after);
        Vec::new()
    }

    /// The records of the tenant that are the same one twice for what such a change asks,
    /// by the id of the setting that asks it. It is refused until someone corrects them.
    fn duplicates<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        before: &'a SettingsState,
        after: &'a SettingsState,
    ) -> BoxFuture<'a, crate::Result<Vec<(Uuid, Duplicates)>>> {
        let _ = (tx, before, after);
        Box::pin(async { Ok(Vec::new()) })
    }

    /// What such a change writes by itself in the records of the tenant, by the id of the
    /// setting that has it do so. Nothing is refused: it is told before.
    fn adjusted<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        before: &'a SettingsState,
        after: &'a SettingsState,
    ) -> BoxFuture<'a, crate::Result<Vec<(Uuid, Adjusted)>>> {
        let _ = (tx, before, after);
        Box::pin(async { Ok(Vec::new()) })
    }

    /// Works out what follows from everything that was just changed, right before it is saved:
    /// its changes are saved with these. What it changes in turn is its own business.
    ///
    /// Asked after each change, whatever it is: it must be quick to have nothing to do.
    fn settle<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, crate::Result<()>> {
        let _ = tx;
        Box::pin(async { Ok(()) })
    }

    /// Asks a person whether to save what they just did, by refusing it with what there is to
    /// know. Nothing is asked once they said yes, nor of programs: see
    /// [`Context::is_asked`](crate::Context).
    fn ask<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, crate::Result<()>> {
        let _ = tx;
        Box::pin(async { Ok(()) })
    }

    /// Refuses such a change as long as records need what goes away: nothing can be
    /// chosen for them, unlike with [`Module::removals`].
    fn check_held<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        before: &'a SettingsState,
        after: &'a SettingsState,
    ) -> BoxFuture<'a, crate::Result<()>> {
        let _ = (tx, before, after);
        Box::pin(async { Ok(()) })
    }

    /// Takes out of these settings what goes away with something that the tenant
    /// made, and leaves the others as if it had never been there.
    fn take_away(&self, state: &mut SettingsState, whole: &Whole) {
        let _ = (state, whole);
    }

    /// The same for something that is archived, not gone: keeps what the others lost
    /// with it, so that it can go back there. `state` has it already, marked, and
    /// `before` is from when it was still there.
    fn put_aside(&self, state: &mut SettingsState, before: &SettingsState, whole: &Whole) {
        let _ = (state, before, whole);
    }

    /// Something is no longer archived: puts back in its other settings what
    /// [`Module::put_aside`] kept of it.
    fn come_back<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, crate::Result<()>> {
        let _ = tx;
        Box::pin(async { Ok(()) })
    }

    /// Its settings that cannot be used as they are, though they are saved.
    /// Something they relied on is not there.
    fn unsound<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, crate::Result<Vec<Usage>>> {
        let _ = tx;
        Box::pin(async { Ok(Vec::new()) })
    }

    /// Refuses that the changes of the settings end, when something in them is still to be
    /// looked at by someone. `ctx` has every right in this copy. No transaction is open
    /// when it is called.
    fn check_closing<'a>(
        &'a self,
        db: &'a Db,
        ctx: &'a Context,
    ) -> BoxFuture<'a, crate::Result<()>> {
        let _ = (db, ctx);
        Box::pin(async { Ok(()) })
    }

    /// The types of record that this tenant no longer has, or that are put aside:
    /// only the history still speaks of them.
    fn former_objects<'a>(
        &'a self,
        tx: &'a mut TenantTx,
    ) -> BoxFuture<'a, crate::Result<Vec<&'static ObjectType>>> {
        let _ = tx;
        Box::pin(async { Ok(Vec::new()) })
    }

    /// Refuses settings that cannot be used as they are, before they are put
    /// anywhere. `blocks` are the modules of the program, as people know them.
    fn check_settings(&self, settings: &SettingsState, blocks: &[Block]) -> crate::Result<()> {
        let _ = (settings, blocks);
        Ok(())
    }

    /// The code that the tenant wrote in these settings, for the screens. It only
    /// goes in production once an administrator accepts it, and whatever gives it
    /// to a browser calls [`check_code`](crate::check_code).
    fn code(&self, settings: &SettingsState) -> crate::Result<Vec<Code>> {
        let _ = settings;
        Ok(Vec::new())
    }

    /// What such a change does to the records that come with the settings, for a
    /// tenant that has those before. [`Module::restructure`] does it.
    fn deliveries<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        before: &'a SettingsState,
        after: &'a SettingsState,
    ) -> BoxFuture<'a, crate::Result<Vec<Delivery>>> {
        let _ = (tx, before, after);
        Box::pin(async { Ok(Vec::new()) })
    }

    /// The widgets that such a change brings to the tenant with its modules, and
    /// where they are.
    fn widgets<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        before: &'a SettingsState,
        after: &'a SettingsState,
    ) -> BoxFuture<'a, crate::Result<Vec<WidgetDelivery>>> {
        let _ = (tx, before, after);
        Box::pin(async { Ok(Vec::new()) })
    }

    /// The views that such a change takes something from, for the programs that read them in
    /// a tenant that has the settings `before`.
    fn broken_views<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        before: &'a SettingsState,
        after: &'a SettingsState,
    ) -> BoxFuture<'a, crate::Result<Vec<BrokenView>>> {
        let _ = (tx, before, after);
        Box::pin(async { Ok(Vec::new()) })
    }

    /// Which of its records go into a copy of a tenant with these settings, and
    /// what is masked there. Nothing else leaves: a table of records that is not
    /// here is empty in the copy.
    fn copied(&self, settings: &SettingsState) -> Vec<CopiedTable> {
        let _ = settings;
        Vec::new()
    }

    /// The records that those of other modules lead to, through what this one
    /// lets the tenant add to their tables: only who each row belongs to and
    /// where it leads.
    fn copied_links(&self, settings: &SettingsState) -> Vec<CopiedTable> {
        let _ = settings;
        Vec::new()
    }

    /// Someone is being anonymised: empties what this module keeps that speaks of them,
    /// in the same transaction. Their own record is for the module that has it.
    fn forget<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        person: &'a Person,
    ) -> BoxFuture<'a, crate::Result<()>> {
        let _ = (tx, person);
        Box::pin(async { Ok(()) })
    }

    /// A backup from before someone was anonymised is being put back: does it again, as it
    /// was done that day, if one of its records is this one. Nothing if it is not there.
    fn anonymise_again<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        done: &'a Anonymised,
    ) -> BoxFuture<'a, crate::Result<()>> {
        let _ = (tx, done);
        Box::pin(async { Ok(()) })
    }

    /// Its types of record that leave after a while, or that could: see
    /// [`crate::retention`].
    fn kept<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, crate::Result<Vec<Kept>>> {
        let _ = tx;
        Box::pin(async { Ok(Vec::new()) })
    }

    /// The day of one of these records has come: empties it of whoever it speaks of, for good,
    /// and archives it. Whoever asks locked it, and made sure that nothing happened since.
    /// Never asked in a copy.
    fn leave<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        kept: &'a Kept,
        id: Uuid,
    ) -> BoxFuture<'a, crate::Result<()>> {
        let _ = (tx, kept, id);
        Box::pin(async { Ok(()) })
    }

    /// Its parts that react to events, its own or those of others.
    fn listeners(&self) -> Vec<Arc<dyn Listener>> {
        Vec::new()
    }

    /// The services of these settings that have a public address: see
    /// [`crate::receivers`]. Once one is gone, so is its address.
    fn receivers(&self, settings: &SettingsState) -> Vec<Uuid> {
        let _ = settings;
        Vec::new()
    }

    /// What anyone can call, under `/api/incoming/<name>`: nobody is known there, and
    /// nothing is checked before. Whatever comes is hostile until it proves otherwise.
    fn public_routes(&self) -> Option<Router<Db>> {
        None
    }

    fn routes(&self) -> Router<Db>;
}

/// Whether a module could not have this name: it is one of PostgreSQL, or one
/// that the kernel uses.
pub(crate) fn is_reserved(name: &str) -> bool {
    RESERVED.contains(&name)
        || name.starts_with("pg_")
        || name.starts_with(own::PREFIX)
        || name == "information_schema"
}

/// Paths used by the kernel under `/api`, and database schemas not available
/// to modules.
const RESERVED: [&str; 22] = [
    "access-profiles",
    "api",
    "auth",
    "connections",
    "environments",
    "events",
    "incoming",
    "kernel",
    "modules",
    "permissions",
    "profiles",
    "public",
    "reference",
    "report",
    "retention",
    "roles",
    "structure",
    "system",
    "teams",
    "tenant",
    "users",
    "v1",
];

#[derive(Debug, thiserror::Error)]
pub enum RegistryError {
    #[error("invalid module name: {0:?}")]
    InvalidName(&'static str),
    #[error("permission {0:?} is not named after its module")]
    InvalidPermission(&'static str),
    #[error("type of object {0:?} is declared twice")]
    DuplicateObject(&'static str),
    #[error("event {0:?} is declared twice")]
    DuplicateEvent(&'static str),
    #[error("event {event:?} is not named after its object: {object}.<what happens>")]
    InvalidEvent {
        object: &'static str,
        event: &'static str,
    },
    #[error("{from:?} leads to {object:?}, that no module declares")]
    UnknownObject {
        /// An event, or a type of object.
        from: &'static str,
        object: &'static str,
    },
    #[error("the structure shows {what:?} of {object:?}, that its module does not declare so")]
    UnknownShown {
        object: &'static str,
        what: &'static str,
    },
    #[error("relation {relation:?} of {object:?} {why}")]
    InvalidRelation {
        object: &'static str,
        relation: &'static str,
        why: &'static str,
    },
    #[error("screen or supplied widget {key:?} {why}")]
    InvalidScreen {
        key: &'static str,
        why: &'static str,
    },
    #[error("listener {0:?} is not named after its module, or exists twice")]
    InvalidListener(&'static str),
    #[error("listener {listener:?} wants event {event:?}, that no module declares")]
    UnknownEvent {
        listener: &'static str,
        event: &'static str,
    },
    #[error("module {0} is registered twice")]
    Duplicate(&'static str),
    #[error("module {module} needs module {dependency}, which is not registered")]
    MissingDependency {
        module: &'static str,
        dependency: &'static str,
    },
    #[error("circular dependency between modules: {0:?}")]
    Cycle(Vec<&'static str>),
    #[error("migration {version} of module {module} was modified after being applied")]
    MigrationChanged { module: &'static str, version: i32 },
    #[error("changes to table {module}.{table} are not tracked: call kernel.track_table")]
    UntrackedTable { module: &'static str, table: String },
    #[error(
        "table {module}.{table} can be written while locked: \
         call kernel.guard_settings or kernel.guard_records, or tell it in unlocked()"
    )]
    UnguardedTable { module: &'static str, table: String },
    #[error(
        "table {0} follows no standard: show it in structure(), as an object or as a part of one"
    )]
    NoStandard(String),
    #[error("table {table} is {standard}, but lacks {lacks}")]
    Substandard {
        table: &'static str,
        standard: &'static str,
        lacks: String,
    },
    #[error(
        "{table}.{column} holds the id of a record: tell in `holdings()` what becomes of it when this record is merged into another"
    )]
    UntoldHolding { table: String, column: String },
    #[error("nothing tells what the settings in {0} are: declare an object, or a part of one")]
    UntoldSettings(&'static str),
    #[error(
        "the database role bypasses tenant isolation: use a role without SUPERUSER nor BYPASSRLS"
    )]
    PrivilegedRole,
    #[error("the database role cannot create the database of a tenant: give it CREATEDB")]
    CannotCreateDatabases,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

/// The set of installed modules, sorted so that each one comes after its
/// dependencies.
pub struct Registry {
    modules: Vec<Arc<dyn Module>>,
    catalogue: Catalogue,
    structure: Arc<structure::View>,
    records: Arc<[RecordType]>,
    screens: Arc<[ScreenType]>,
    listeners: Vec<Arc<dyn Listener>>,
    backups: PathBuf,
    files: PathBuf,
    sharing: Sharing,
    calls: u32,
    scripts: Arc<Runner>,
    report_tool: Option<ReportTool>,
}

impl std::fmt::Debug for Registry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.names()).finish()
    }
}

impl Registry {
    pub fn new(mut pending: Vec<Box<dyn Module>>) -> Result<Self, RegistryError> {
        let names: Vec<_> = pending.iter().map(|m| m.name()).collect();
        for (i, module) in pending.iter().enumerate() {
            let name = module.name();
            let well_formed =
                !name.is_empty() && name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_');
            if !well_formed || is_reserved(name) {
                return Err(RegistryError::InvalidName(name));
            }
            for permission in module.permissions() {
                let prefix = permission.name().split_once('.').map(|(prefix, _)| prefix);
                if prefix != Some(name) {
                    return Err(RegistryError::InvalidPermission(permission.name()));
                }
            }
            if names[..i].contains(&name) {
                return Err(RegistryError::Duplicate(name));
            }
            for &dependency in module.dependencies() {
                if !names.contains(&dependency) {
                    return Err(RegistryError::MissingDependency {
                        module: name,
                        dependency,
                    });
                }
            }
        }

        let mut modules: Vec<Arc<dyn Module>> = Vec::with_capacity(pending.len());
        while !pending.is_empty() {
            let ready = pending.iter().position(|candidate| {
                candidate
                    .dependencies()
                    .iter()
                    .all(|dependency| modules.iter().any(|m| m.name() == *dependency))
            });
            match ready {
                Some(index) => modules.push(pending.remove(index).into()),
                None => {
                    return Err(RegistryError::Cycle(
                        pending.iter().map(|m| m.name()).collect(),
                    ));
                }
            }
        }
        let objects = auth::OBJECTS.iter().chain(&environments::OBJECTS);
        let objects = objects.chain(modules.iter().flat_map(|m| m.objects()));
        let catalogue = Catalogue::new(objects.collect(), Settings::new(modules.clone()).blocks());
        check_events(&catalogue)?;
        let told = modules
            .iter()
            .filter_map(|m| Some((m.structure()?, m.objects())));
        let structure = structure::view(&told.collect::<Vec<_>>(), &catalogue)?;
        for module in &modules {
            standard::check(module.as_ref(), &modules)?;
        }
        let records = records::of(&modules)?;
        let screens = screens::of(&modules, &records)?;
        let settings = Settings::new(modules.clone());
        if let Some(table) = settings.untold() {
            return Err(RegistryError::UntoldSettings(table));
        }
        let mut listeners: Vec<Arc<dyn Listener>> = Vec::new();
        for module in &modules {
            for listener in module.listeners() {
                let name = listener.name();
                let prefix = name.split_once('.').map(|(prefix, _)| prefix);
                if prefix != Some(module.name()) || listeners.iter().any(|l| l.name() == name) {
                    return Err(RegistryError::InvalidListener(name));
                }
                for event in listener.events() {
                    // Those of the system database are not handed to anyone.
                    let object = event.split_once('.').and_then(|(o, _)| catalogue.object(o));
                    let common = object.is_none_or(|object| object.is_common());
                    if common || catalogue.event(event).is_none() {
                        return Err(RegistryError::UnknownEvent {
                            listener: name,
                            event,
                        });
                    }
                }
                listeners.push(listener);
            }
        }
        Ok(Self {
            modules,
            catalogue,
            structure: Arc::new(structure),
            records,
            screens,
            listeners,
            backups: std::env::temp_dir().join("crm-backups"),
            files: std::env::temp_dir().join("crm-files"),
            sharing: Sharing::default(),
            calls: 600,
            scripts: Arc::default(),
            report_tool: None,
        })
    }

    /// Where databases are saved before their settings change. In the temporary
    /// files otherwise, that do not last.
    pub fn with_backups(mut self, folder: PathBuf) -> Self {
        self.backups = folder;
        self
    }

    /// Where the files of the records are. In the temporary files otherwise, that do not last.
    pub fn with_files(mut self, folder: PathBuf) -> Self {
        self.files = folder;
        self
    }

    pub(crate) fn backups(&self) -> &std::path::Path {
        &self.backups
    }

    /// Most connections to one server, with those to the system database. Those
    /// that make, copy or measure a database, a few at most, come on top.
    pub fn with_connections(mut self, most: u32) -> Self {
        self.sharing.most = most;
        self
    }

    /// Longest wait for a transaction in the database of a tenant. Whoever asks is then
    /// told to come back later.
    pub fn with_patience(mut self, patience: Duration) -> Self {
        self.sharing.patience = patience;
        self
    }

    /// Most calls in a minute that a tenant may allow to each API connection.
    pub fn with_calls(mut self, most: u32) -> Self {
        self.calls = most;
        self
    }

    /// What people make reports with. Nobody is offered to otherwise.
    pub fn with_report_tool(mut self, tool: ReportTool) -> Self {
        self.report_tool = Some(tool);
        self
    }

    /// What runs the scripts of the tenants: this very program otherwise, that has to
    /// answer to [`crm_scripts::COMMAND`].
    pub fn with_scripts(mut self, runner: Runner) -> Self {
        self.scripts = Arc::new(runner);
        self
    }

    /// What can happen in the installed modules.
    pub fn catalogue(&self) -> &Catalogue {
        &self.catalogue
    }

    /// Hands events to the modules that listen, once started.
    pub fn dispatcher(&self, db: Db) -> Dispatcher {
        Dispatcher::new(db, self.catalogue.clone(), self.listeners.clone())
    }

    pub fn names(&self) -> Vec<&'static str> {
        self.modules.iter().map(|m| m.name()).collect()
    }

    /// Permissions that roles can grant.
    pub fn permissions(&self) -> Vec<Permission> {
        let permissions = self.modules.iter().flat_map(|m| m.permissions());
        permissions.chain(&auth::PERMISSIONS).copied().collect()
    }

    fn assignments(&self) -> Vec<&'static Assignment> {
        self.modules.iter().flat_map(|m| m.assignments()).collect()
    }

    /// Checks that the system database is safe to use, and brings its schema
    /// up to date. Those of the tenants are when they are first opened: one in
    /// trouble does not prevent the others from working.
    ///
    /// Without the secret key, only the server of the system database can be used.
    pub async fn open(
        &self,
        system: PgPool,
        secret_key: Option<SecretKey>,
    ) -> Result<Db, RegistryError> {
        let (privileged, creator): (bool, bool) = sqlx::query_as(
            "SELECT rolsuper OR rolbypassrls, rolcreatedb
             FROM pg_roles WHERE rolname = current_user",
        )
        .fetch_one(&system)
        .await?;
        if privileged {
            return Err(RegistryError::PrivilegedRole);
        }
        if !creator {
            return Err(RegistryError::CannotCreateDatabases);
        }
        migrate::system(&system).await?;
        Ok(Db::new(
            system,
            secret_key,
            Folders {
                backups: self.backups.clone(),
                files: self.files.clone(),
            },
            self.sharing,
            Calls::new(self.calls),
            Programs {
                scripts: self.scripts.clone(),
                report_tool: self.report_tool.clone(),
            },
            Content {
                settings: Settings::new(self.modules.clone()),
                records: self.records.clone(),
                screens: self.screens.clone(),
                listeners: self.listeners.clone(),
                structure: self.structure.clone(),
                catalogue: self.catalogue.clone(),
            },
        ))
    }

    /// The whole HTTP API. Everything under `/api` requires authentication, except
    /// signing in and installing under `/api/auth`, what agents do to be let in under
    /// `/api/oauth`, and what other programs send under
    /// `/api/incoming`.
    pub fn router(&self, db: Db, oidc: impl Into<Arc<Oidc>>) -> Router {
        let names = self.names();
        let oidc = oidc.into();
        let caller = oidc.caller();
        let mut api = Router::new()
            .route("/modules", get(async move || Json(names)))
            .route(
                "/structure",
                get(async |State(db): State<Db>, ctx: Context| {
                    let mut tx = db.begin(&ctx, Permission::Member).await?;
                    tx.structure().await.map(Json)
                }),
            )
            .merge(auth::member_routes(
                self.permissions(),
                self.assignments(),
                oidc.clone(),
            ))
            .merge(auth::provider_routes(oidc.clone()))
            .merge(auth::site_routes(oidc.clone()))
            .merge(emails::company_routes(oidc.clone()))
            .merge(environments::routes(oidc.clone()))
            .merge(retention::routes())
            .merge(events::routes(
                self.catalogue.clone(),
                self.listeners.clone(),
            ));
        for module in &self.modules {
            api = api.nest(&format!("/{}", module.name()), module.routes());
        }
        for routes in self.modules.iter().filter_map(|module| module.published()) {
            api = api.nest(auth::PUBLISHED, routes);
        }
        let mut contract = Router::new();
        for routes in self.modules.iter().filter_map(|module| module.contract()) {
            contract = contract.nest(&format!("/api{}", auth::PUBLISHED), routes);
        }
        let mut incoming = Router::new().nest("/report-tool", auth::report_tool_routes());
        for module in &self.modules {
            if let Some(routes) = module.public_routes() {
                incoming = incoming.nest(&format!("/{}", module.name()), routes);
            }
        }
        // What the modules call other sites with.
        let api = api.layer(Extension(caller));
        let api = api.layer(middleware::from_fn_with_state(db.clone(), numbers::replay));
        let api = api.layer(middleware::from_fn_with_state(
            db.clone(),
            auth::authenticate,
        ));
        let api = api.layer(middleware::from_fn_with_state(
            oidc.clone(),
            auth::tell_where,
        ));
        Router::new()
            .route("/health", get(health))
            .nest("/api", api)
            .nest("/api/incoming", incoming)
            .merge(contract)
            .with_state(db.clone())
            .merge(auth::discovery(oidc.clone()))
            .nest("/api/oauth", auth::agent_routes(db.clone(), oidc.clone()))
            .nest("/api/reference", countries::routes(db.clone()))
            .nest(
                "/api/auth",
                auth::sign_in_routes(db.clone(), oidc).merge(auth::setup_routes(db)),
            )
    }
}

fn check_events(catalogue: &Catalogue) -> Result<(), RegistryError> {
    for (i, object) in catalogue.objects().enumerate() {
        if catalogue.objects().take(i).any(|o| o.name == object.name) {
            return Err(RegistryError::DuplicateObject(object.name));
        }
        for (j, event) in object.events.iter().enumerate() {
            let what = event.name().strip_prefix(object.name);
            let what = what.and_then(|rest| rest.strip_prefix('.'));
            if what.is_none_or(|what| what.is_empty() || what.contains('.')) {
                return Err(RegistryError::InvalidEvent {
                    object: object.name,
                    event: event.name(),
                });
            }
            if object.events[..j].iter().any(|e| e.name() == event.name()) {
                return Err(RegistryError::DuplicateEvent(event.name()));
            }
            for &related in event.related {
                if catalogue.object(related).is_none() {
                    return Err(RegistryError::UnknownObject {
                        from: event.name(),
                        object: related,
                    });
                }
            }
        }
        let links = object.parts.iter().map(|part| part.links);
        for &(_, linked) in links.chain([object.links]).flatten() {
            if catalogue.object(linked).is_none() {
                return Err(RegistryError::UnknownObject {
                    from: object.name,
                    object: linked,
                });
            }
        }
    }
    Ok(())
}

async fn health(State(db): State<Db>) -> crate::Result<&'static str> {
    sqlx::query("SELECT 1").execute(db.system()).await?;
    Ok("ok")
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake(&'static str, &'static [&'static str]);

    impl Module for Fake {
        fn name(&self) -> &'static str {
            self.0
        }
        fn dependencies(&self) -> &'static [&'static str] {
            self.1
        }
        fn migrations(&self) -> &'static [Migration] {
            &[]
        }
        fn routes(&self) -> Router<Db> {
            Router::new()
        }
    }

    fn registry(modules: Vec<Fake>) -> Result<Registry, RegistryError> {
        Registry::new(
            modules
                .into_iter()
                .map(|m| Box::new(m) as Box<dyn Module>)
                .collect(),
        )
    }

    #[test]
    fn sorts_modules_after_their_dependencies() {
        let registry = registry(vec![
            Fake("invoices", &["orders", "accounts"]),
            Fake("orders", &["accounts"]),
            Fake("accounts", &[]),
        ])
        .unwrap();
        assert_eq!(registry.names(), ["accounts", "orders", "invoices"]);
    }

    #[test]
    fn rejects_inconsistent_sets() {
        assert!(matches!(
            registry(vec![Fake("orders", &["accounts"])]),
            Err(RegistryError::MissingDependency { .. })
        ));
        assert!(matches!(
            registry(vec![Fake("a", &["b"]), Fake("b", &["a"])]),
            Err(RegistryError::Cycle(_))
        ));
        assert!(matches!(
            registry(vec![Fake("a", &[]), Fake("a", &[])]),
            Err(RegistryError::Duplicate("a"))
        ));
        for name in ["", "kernel", "users", "pg_x", "m_x", "a; DROP"] {
            assert!(matches!(
                registry(vec![Fake(name, &[])]),
                Err(RegistryError::InvalidName(_))
            ));
        }
    }
}
