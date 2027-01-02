//! What a program does with the workflows of « Modules »: the same as the screen, with the
//! same refusals, in one save for each call. Everything it says becomes lines, for a whole
//! workflow or for a single thing in it: see [`crate::drafting`].

use std::collections::BTreeMap;

use crm_filling::copies;
use crm_guards::Catalogue;
use crm_kernel::actions::Action;
use crm_kernel::auth;
use crm_kernel::building::{Built, Form, Parts, Site, Wrong};
use crm_kernel::culture::{self, Labels, Language, Names};
use crm_kernel::deeds::Deed;
use crm_kernel::elements::{Detail, Element, Kind as Of, Section, fixed_id};
use crm_kernel::fields::{Field as Asked, Kind as AskedKind};
use crm_kernel::parameters::{Parameter, ParameterChoice, ParameterKind};
use crm_kernel::views::{Column, Kind as Told, Line, Lines, Table};
use crm_kernel::{Error, Reason as Common, Result, TenantTx};
use crm_presets::Fill;
use crm_schemas::{
    BASE, CREATE_MODULES, GENERAL, ModuleAction, block_of, check_confirmed, confirmed, module_lock,
    naming, together,
};
use crm_services::FieldKind;
use serde::Serialize;
use serde_json::{Value, json};
use ts_rs::TS;
use uuid::Uuid;

use crate::asking;
use crate::building_words::*;
use crate::composing::{self, ComposeInput, Why, Written};
use crate::drafting::{self as lines, About, Draft, Given, lines_of, text};
use crate::model::{Action as Made, Definition, Moment, Step, check_key};
use crate::sources::{Checks, Target};
use crate::store::{self, Workflow, WorkflowInput, WorkflowUpdate, heard};
use crate::wrongs::Wrongs;
use crate::{Reason, WORKFLOWS, automations, following};

/// What can be done with a workflow: the buttons of its screen, and what a program is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum WorkflowDeed {
    Add,
    Change,
    Delete,
}

impl WorkflowDeed {
    const ALL: [Self; 3] = [Self::Add, Self::Change, Self::Delete];

    const fn names(self) -> Names {
        match self {
            Self::Add => Names::new(
                "Créer le workflow",
                "Create the workflow",
                "Crear el workflow",
                "Workflow erstellen",
                "Crea il workflow",
            ),
            Self::Change => Names::new(
                "Modifier le workflow",
                "Change the workflow",
                "Modificar el workflow",
                "Workflow ändern",
                "Modifica il workflow",
            ),
            Self::Delete => Names::new(
                "Supprimer le workflow",
                "Delete the workflow",
                "Eliminar el workflow",
                "Workflow löschen",
                "Elimina il workflow",
            ),
        }
    }
}

/// For the screens: the same for each workflow.
pub async fn actions(tx: &mut TenantTx) -> Result<Vec<Action<WorkflowDeed>>> {
    let lock = module_lock(tx).await?;
    let all = WorkflowDeed::ALL.into_iter();
    Ok(all
        .map(|one| Action::new(one, one.names(), lock.as_ref()))
        .collect())
}

const ADD_A_WORKFLOW: &str = "add_workflow";
const ARRANGE_KEY: &str = "arrange";
const UPDATE: &str = "update";
const DELETE: &str = "delete";
const REMOVE: &str = "remove";
const MOVE_KEY: &str = "move";
const TRY_KEY: &str = "try";
const ADD_A_START: &str = "add_start";
const ADD_A_STEP: &str = "add_step";
const ADD_AN_EVENT: &str = "add_event";
const ADD_A_CASE: &str = "add_case";
const ADD_AN_ACTION: &str = "add_action";

const KEY_KEY: &str = lines::KEY;
const OBJECT_KEY: &str = "object";
const MULTIPLE_KEY: &str = "multiple";
const POSITION_KEY: &str = "position";
const RECORD_KEY: &str = "record";

// ---- What is inside a workflow

/// Something in a workflow. The ranks are those of its definition.
#[derive(Clone)]
enum At {
    Workflow,
    Start(usize),
    Step(usize),
    /// What can happen at a step: its name there, and the ranks of its cases.
    Event(usize, String, Vec<usize>),
    Case(usize, String, Vec<usize>, usize),
    Action(usize, Moment, usize),
}

struct Spot {
    workflow: Workflow,
    at: At,
}

/// What something inside is called by, as long as its key is the same.
pub fn id_of(kind: Of, workflow: Uuid, key: &str) -> Uuid {
    fixed_id(kind.told().key, &format!("{workflow}:{key}"))
}

/// Everything inside, with its kind and its key.
fn inside(definition: &Definition) -> Vec<(Of, String, At)> {
    let starts = 0..definition.starts.len();
    let mut all: Vec<_> = starts
        .map(|rank| (Of::Start, lines::start_key(rank), At::Start(rank)))
        .collect();
    for (place, step) in definition.steps.iter().enumerate() {
        all.push((Of::Step, step.key.clone(), At::Step(place)));
        for one in lines::happenings(step) {
            let (name, ranks) = (one.key, one.ranks);
            let key = lines::happening_key(&step.key, &name);
            all.push((
                Of::StepEvent,
                key,
                At::Event(place, name.clone(), ranks.clone()),
            ));
            for rank in 0..ranks.len() {
                let key = lines::case_key(&step.key, &name, rank);
                let at = At::Case(place, name.clone(), ranks.clone(), rank);
                all.push((Of::Case, key, at));
            }
        }
        for moment in Moment::ALL {
            for (rank, action) in step.list(moment).iter().enumerate() {
                let at = At::Action(place, moment, rank);
                all.push((Of::Action, action.key.clone(), at));
            }
        }
    }
    all
}

async fn find(tx: &mut TenantTx, id: Uuid) -> Result<Option<(Of, String, Spot)>> {
    for workflow in store::all(tx).await? {
        let mut all = inside(&workflow.definition).into_iter();
        let found = all.find(|(kind, key, _)| id_of(*kind, workflow.id, key) == id);
        if let Some((kind, key, at)) = found {
            return Ok(Some((kind, key, Spot { workflow, at })));
        }
    }
    Ok(None)
}

pub async fn element(tx: &mut TenantTx, id: Uuid) -> Result<Option<Element>> {
    let Some((kind, key, Spot { workflow, at })) = find(tx, id).await? else {
        return Ok(None);
    };
    let board = Board::of(tx, &workflow).await?;
    Ok(Some(Element {
        id,
        table: None,
        kind,
        labels: board.name_of(&workflow, &at),
        key: Some(key),
        module: Some(workflow.module),
        supplied: false,
        archived_at: None,
    }))
}

async fn spot(tx: &mut TenantTx, site: &Site) -> Result<Option<Spot>> {
    let Site::Element(element) = site else {
        return Ok(None);
    };
    spot_of(tx, element).await
}

async fn spot_of(tx: &mut TenantTx, element: &Element) -> Result<Option<Spot>> {
    if element.archived_at.is_some() {
        return Ok(None);
    }
    if element.table == Some(WORKFLOWS) {
        let workflow = store::current(tx, element.id).await?;
        let at = At::Workflow;
        return Ok(Some(Spot { workflow, at }));
    }
    let is_inside = matches!(
        element.kind,
        Of::Start | Of::Step | Of::StepEvent | Of::Case | Of::Action
    );
    if !is_inside {
        return Ok(None);
    }
    Ok(find(tx, element.id).await?.map(|(.., spot)| spot))
}

// ---- What can be chosen

/// What the workflows of a module can use.
pub struct Board {
    catalogue: Catalogue,
    /// Type of the records that follow it. Empty until it is chosen.
    pub object: String,
    pub languages: Vec<Language>,
    pub events: Vec<ParameterChoice>,
    pub objects: Vec<ParameterChoice>,
    guards: Vec<ParameterChoice>,
    services: Vec<ParameterChoice>,
    sent: Vec<ParameterChoice>,
    automations: Vec<ParameterChoice>,
    roles: Vec<ParameterChoice>,
    teams: Vec<ParameterChoice>,
    /// Who can be given a record when nobody of a team is free.
    people: Vec<ParameterChoice>,
    /// Whether it has some from before buttons were those of the pages. None can be added.
    has_buttons: bool,
    /// The fields that a button can ask for.
    asked: Vec<Asked>,
    /// What a text can read, before the list of it.
    holes: Names,
}

/// Any of its names rather than none.
pub fn said(labels: &Labels, language: Language) -> String {
    let own = labels.get(language).filter(|name| !name.is_empty());
    let any = || labels.iter().next().map(|(_, name)| name);
    own.or_else(any).unwrap_or_default().to_owned()
}

/// « Compte · Modification ».
pub fn of(from: &Labels, what: &Labels) -> Labels {
    Labels::in_each(|language| format!("{} · {}", said(from, language), said(what, language)))
}

pub fn name_among(all: &[ParameterChoice], key: &str) -> Labels {
    let found = all.iter().find(|one| one.value == key);
    found.map_or_else(|| Labels::in_every_language(key), |one| one.names.clone())
}

impl Board {
    async fn load(tx: &mut TenantTx, module: &str, object: &str) -> Result<Self> {
        Self::with(tx, (module, object), (false, HOLES)).await
    }

    async fn of(tx: &mut TenantTx, workflow: &Workflow) -> Result<Self> {
        let board = Self::load(tx, &workflow.module, &workflow.object).await?;
        Ok(Self {
            has_buttons: workflow.definition.buttons().next().is_some(),
            ..board
        })
    }

    /// For the boxes of an automation: they also call the services that take time.
    pub async fn for_boxes(
        tx: &mut TenantTx,
        module: &str,
        object: &str,
        holes: Names,
    ) -> Result<Self> {
        Self::with(tx, (module, object), (true, holes)).await
    }

    async fn with(
        tx: &mut TenantTx,
        (module, object): (&str, &str),
        (can_last, holes): (bool, Names),
    ) -> Result<Self> {
        let catalogue = Catalogue::load_with_values(tx).await?;
        let needs = crm_schemas::needs_of(tx, module).await?;
        let modules = crm_schemas::module_names(tx).await?;
        let choice = |value: String, names: Labels, of: &str| {
            let reached = of == module || needs.iter().any(|one| one == of);
            let module = of.to_owned();
            let far = (!reached).then(|| Error::invalid(Reason::WorkflowOutOfReach { module }));
            ParameterChoice::new(value, names).off(far.as_ref())
        };
        let module_name = |key: &str| {
            let name = modules.get(key).cloned();
            name.unwrap_or_else(|| Labels::in_every_language(key))
        };
        let (mut events, mut objects) = (Vec::new(), Vec::new());
        for record in catalogue.records() {
            let object = record.object;
            let (block, name) = (block_of(object.name), Labels::from(object.names));
            objects.push(choice(object.name.to_owned(), name, block));
        }
        for (object, event) in heard(&catalogue) {
            let names = of(&object.names.into(), &event.names().into());
            events.push(choice(
                event.name().to_owned(),
                names,
                block_of(object.name),
            ));
        }
        let mut sent = Vec::new();
        for event in crm_schemas::business_events(tx).await? {
            let names = of(&module_name(&event.module), &event.labels);
            let name = format!("{}.{}", crm_kernel::events::BUSINESS, event.key);
            events.push(choice(name, names.clone(), &event.module));
            sent.push(choice(event.target(), names, &event.module));
        }
        let guards = crm_guards::all(tx).await?.into_iter();
        let guards = guards.filter(|one| one.other.is_none()).map(|one| {
            let about = match catalogue.record(&one.object) {
                Ok(record) => record.object.names.into(),
                Err(_) => name_among(&sent, &one.object),
            };
            ParameterChoice::new(one.key, of(&about, &one.labels))
        });
        let guards = guards.collect();
        let services = crm_services::offers(tx, None).await?.into_iter();
        let services = services.filter(|one| can_last || !one.lasts).map(|one| {
            let from = one.module.clone().unwrap_or_else(|| module.to_owned());
            choice(one.name, one.labels, &from)
        });
        let services = services.collect();
        let automations = automations::as_workflows(tx).await?.into_iter();
        let automations = automations.map(|one| {
            let name = automations::name_of(&one.module, &one.key);
            choice(name, one.labels, &one.module)
        });
        let automations = automations.collect();
        let roles = auth::role_names(tx).await?.into_iter();
        let roles = roles.map(|one| ParameterChoice::new(one.id.to_string(), one.labels()));
        let by_id = |(id, name): (Uuid, String)| {
            ParameterChoice::new(id.to_string(), Labels::in_every_language(&name))
        };
        let teams = auth::team_names(tx).await?.into_iter().map(by_id).collect();
        let people = auth::member_names(tx)
            .await?
            .into_iter()
            .map(by_id)
            .collect();
        let asked = match catalogue.record(object).ok().cloned() {
            Some(record) => asking::offered(tx, &record).await?,
            None => Vec::new(),
        };
        Ok(Self {
            object: object.to_owned(),
            languages: culture::languages(tx).await?,
            events,
            objects,
            guards,
            services,
            sent,
            automations,
            roles: roles.collect(),
            teams,
            people,
            has_buttons: false,
            asked,
            holes,
            catalogue,
        })
    }

    pub fn about(&self) -> About<'_> {
        About {
            catalogue: &self.catalogue,
            object: &self.object,
        }
    }

    fn guard(&self, key: Option<&str>) -> Labels {
        key.map_or(ALWAYS.into(), |key| name_among(&self.guards, key))
    }

    fn event(&self, way: &crate::model::Transition) -> Labels {
        match (&way.button, &way.event) {
            (Some(button), _) => button.labels.clone(),
            (None, Some(event)) => name_among(&self.events, event),
            (None, None) => RECORDS_READY.into(),
        }
    }

    pub fn action(&self, action: &Made) -> Labels {
        let service = name_among(&self.services, &action.service);
        match action.makes() {
            Some(object) => of(&service, &name_among(&self.objects, object)),
            None => service,
        }
    }

    /// As people read it.
    fn name_of(&self, workflow: &Workflow, at: &At) -> Labels {
        let definition = &workflow.definition;
        let way = |step: &usize, rank: usize| &definition.steps[*step].transitions[rank];
        match at {
            At::Workflow => workflow.labels.clone(),
            At::Start(rank) => name_among(&self.events, &definition.starts[*rank].event),
            At::Step(step) => definition.steps[*step].labels.clone(),
            At::Event(step, _, ranks) => self.event(way(step, ranks[0])),
            At::Case(step, _, ranks, rank) => {
                let way = way(step, ranks[*rank]);
                of(&self.event(way), &self.guard(way.guard.as_deref()))
            }
            At::Action(step, moment, rank) => {
                self.action(&definition.steps[*step].list(*moment)[*rank])
            }
        }
    }

    /// The fields of the record followed: `status`, `extended.due`.
    fn own_fields(&self) -> impl Iterator<Item = (&str, &Labels)> {
        let all = self.catalogue.all_of(&self.object).iter();
        let all = all.filter(|one| !one.archived && !one.of_link);
        all.map(|one| (one.key.as_str(), &one.labels))
    }
}

// ---- What is asked

pub fn asked(key: impl Into<String>, names: impl Into<Labels>, kind: ParameterKind) -> Parameter {
    Parameter::new(key, names, GENERAL, kind)
}

pub fn choice(key: &str, names: Names, all: &[ParameterChoice]) -> Parameter {
    asked(key, names, ParameterKind::Choice).choices(all.to_vec())
}

pub fn listed(key: &str, names: Names, all: &[(&str, Names)]) -> Parameter {
    let all = all
        .iter()
        .map(|(key, names)| ParameterChoice::new(*key, *names));
    asked(key, names, ParameterKind::Choice).choices(all.collect())
}

const UNITS: [(&str, Names); 3] = [("minute", MINUTES), ("hour", HOURS), ("day", DAYS)];
const MOMENTS: [(&str, Names); 3] = [("enter", ENTERING), ("during", DURING), ("exit", LEAVING)];
const QUANTITIES: [(&str, Names); 3] = [("all", ALL), ("at_least", AT_LEAST_ONES), ("none", NONE)];
const BOUNDS: [(&str, Names); 5] = [
    ("at_least", AT_LEAST),
    ("above", ABOVE),
    ("equal", EQUAL),
    ("below", BELOW),
    ("at_most", AT_MOST),
];
const CHOOSES: [(&str, Names); 2] = [("turn", IN_TURN), ("least", LEAST_BUSY)];
const SINCES: [(&str, Names); 2] = [("entered", ENTERED), ("left", LEFT)];

impl Board {
    /// The names in each language, where none is asked for: in a line, it may be there already.
    fn texts(&self, key: &str, names: Names) -> Vec<Parameter> {
        let all = crm_schemas::asked_texts(key, names, &self.languages).into_iter();
        let all = all.map(|one| Parameter {
            required: false,
            group: GENERAL,
            ..one
        });
        let mut all: Vec<_> = all.collect();
        // Keys are made from it.
        let english = format!("{key}.{}", Language::En.code());
        if !all.iter().any(|one| one.key == english) {
            let names = Labels::in_each(|language| format!("{} (en)", names.get(language)));
            all.push(asked(english, names, ParameterKind::Text));
        }
        all
    }

    fn change(&self) -> Vec<Parameter> {
        let keys: Vec<_> = self.own_fields().map(|(key, _)| key).collect();
        let about = match keys.is_empty() {
            true => CHANGED_LATER.into(),
            false => naming(CHANGED_HELP, &[Labels::in_every_language(&keys.join(", "))]),
        };
        let text = |key: &str, names: Names| asked(key, names, ParameterKind::Text);
        vec![
            text("change_field", CHANGED).help(about),
            text("change_from", FROM).help(ANY_VALUE),
            text("change_to", TO).help(ANY_VALUE),
        ]
    }

    fn event_choice(&self) -> Parameter {
        choice("event", EVENT, &self.events).help(WITHIN_REACH)
    }

    pub fn start(&self) -> Vec<Parameter> {
        let mut all = vec![
            self.event_choice(),
            choice("guard", GUARD, &self.guards).help(GUARD_HELP),
        ];
        all.extend(self.change());
        all.push(asked("follows", FOLLOWS, ParameterKind::Text).help(FOLLOWS_HELP));
        all
    }

    fn step(&self) -> Vec<Parameter> {
        let mut all = self.texts("labels", NAME);
        let fields = self.own_fields();
        let fields = fields.filter(|(key, _)| key.starts_with("extended."));
        let fields = fields.map(|(key, labels)| ParameterChoice::new(key, labels.clone()));
        all.extend([
            asked("fields", FIELDS, ParameterKind::Choices).choices(fields.collect()),
            asked("expires_after", EXPIRES_AFTER, ParameterKind::Number).help(EXPIRES_HELP),
            listed("expires_unit", UNIT, &UNITS),
            asked("expires_to", EXPIRES_TO, ParameterKind::Text),
            asked("normal", NORMAL, ParameterKind::Number).help(NORMAL_HELP),
            listed("normal_unit", UNIT, &UNITS),
        ]);
        all
    }

    /// What the cases of something share.
    fn happening(&self, has_button: bool) -> Vec<Parameter> {
        let fields = |key: &str, names: Names| {
            let choices = self.asked.iter();
            let choices = choices.map(|one| ParameterChoice::new(&one.key, one.labels.clone()));
            asked(key, names, ParameterKind::Choices).choices(choices.collect())
        };
        let mut all = vec![self.event_choice()];
        if has_button {
            all.extend(self.texts("labels", BUTTON_TEXT));
            all.extend([
                asked("confirm", CONFIRM, ParameterKind::YesNo),
                asked("question", QUESTION, ParameterKind::LongText),
                asked("roles", ROLES, ParameterKind::Choices)
                    .choices(self.roles.clone())
                    .help(ROLES_HELP),
                fields("asks", ASKS).help(ASKS_HELP),
                fields("asks_required", ASKS_REQUIRED),
                fields("asks_filled", ASKS_FILLED),
            ]);
        }
        all.extend([
            asked("follows", FOLLOWS, ParameterKind::Text).help(FOLLOWS_HELP),
            asked("match_field", MATCH_FIELD, ParameterKind::Text).help(MATCH_HELP),
            asked("match_to", MATCH_TO, ParameterKind::Text),
        ]);
        all.extend(self.texts("otherwise", OTHERWISE));
        all
    }

    fn case(&self) -> Vec<Parameter> {
        let mut all = vec![choice("guard", GUARD, &self.guards).help(GUARD_HELP)];
        all.extend(self.change());
        all.extend([
            choice("awaits", AWAITS, &self.objects).help(AWAITS_HELP),
            choice("awaits_filter", AWAITS_FILTER, &self.guards),
            listed("awaits_quantity", QUANTITY, &QUANTITIES),
            asked("awaits_least", LEAST, ParameterKind::Number),
            choice("awaits_guard", FULFIL, &self.guards),
            asked("total_field", TOTAL, ParameterKind::Text),
            listed("total_is", TOTAL_IS, &BOUNDS),
            asked("total_value", TOTAL_VALUE, ParameterKind::Number),
            asked("to", GOES_TO, ParameterKind::Text),
        ]);
        all
    }

    pub fn of_action(&self) -> Vec<Parameter> {
        vec![
            listed("moment", MOMENT, &MOMENTS),
            choice("service", SERVICE, &self.services).help(WITHIN_REACH),
            choice(OBJECT_KEY, OBJECT, &self.objects).help(WITHIN_REACH),
            asked("field", FIELD_TO_FILL, ParameterKind::Text).help(FIELD_HELP),
            choice("event", SENDS, &self.sent).help(WITHIN_REACH),
            choice("automation", AUTOMATION, &self.automations).help(WITHIN_REACH),
            asked("find_first", FIND_FIRST, ParameterKind::YesNo).help(FIND_FIRST_HELP),
            choice("guard", GUARD, &self.guards).help(GUARD_HELP),
            asked("after", AFTER, ParameterKind::Number).help(AFTER_HELP),
            listed("unit", UNIT, &UNITS),
        ]
    }

    /// `told`: the fields of each action, once they are known.
    /// `of`: the column that says whose value each one is, when there are several.
    pub fn values(&self, told: Option<Labels>, of: Option<(&str, Names)>) -> Parameter {
        let text = |key: &str, names: Names| asked(key, names, ParameterKind::Text);
        let mut columns = Vec::new();
        if let Some((key, names)) = of {
            columns.push(text(key, names));
        }
        columns.extend([
            text("field", FIELD),
            text("value", VALUE).help(VALUE_HELP),
            text("source", SOURCE),
            asked("days", DAYS_AFTER, ParameterKind::Number),
            listed("since", SINCE, &SINCES),
            asked("text", TEXT, ParameterKind::LongText).help(self.holes()),
            choice("guard", CASE_IF, &self.guards),
            choice("team", IN_TEAM, &self.teams),
            listed("way", CHOOSE, &CHOOSES),
            asked("most", MOST_EACH, ParameterKind::Number),
            choice("otherwise", NOBODY_FREE, &self.people),
        ]);
        let told = told.unwrap_or_else(|| VALUES_LATER.into());
        asked(lines::VALUES, VALUES, ParameterKind::Lines)
            .columns(columns)
            .help(together(&[VALUES_HELP.into(), told]))
    }

    /// What a text can read.
    fn holes(&self) -> Labels {
        let record = self.catalogue.record(&self.object).ok();
        let all = record.map(|record| copies::holes(&self.catalogue, record));
        let all = all.unwrap_or_default();
        Labels::in_each(|language| {
            let told = all
                .iter()
                .map(|one| format!("{} ({})", one.key, said(&one.labels, language)));
            let told: Vec<_> = told.collect();
            format!("{} {}", self.holes.get(language), told.join(", "))
        })
    }

    /// The whole of it.
    fn tables(&self, told: Option<Labels>) -> Vec<Parameter> {
        let key = |help: Names| asked(KEY_KEY, KEY, ParameterKind::Text).help(help);
        let step = || asked("step", STEP, ParameterKind::Text);
        let table = |name: &str, names: Names, help: Names, columns: Vec<Parameter>| {
            let table = asked(name, names, ParameterKind::Lines);
            table.columns(columns).help(help)
        };
        let with = |mut first: Vec<Parameter>, others: Vec<Parameter>| {
            first.extend(others);
            first
        };
        let button = asked("button", BUTTON, ParameterKind::Text).help(BUTTON_HELP);
        let mut first = vec![key(KEY_HELP), step()];
        first.extend(self.has_buttons.then_some(button));
        let mut ways = with(first, self.happening(self.has_buttons));
        ways.extend(self.case());
        vec![
            table(
                lines::STARTS,
                STARTS,
                STARTS_HELP,
                with(vec![key(KEY_HELP)], self.start()),
            ),
            table(
                lines::STEPS,
                STEPS,
                STEPS_HELP,
                with(vec![key(NEW_KEY_HELP)], self.step()),
            ),
            table(lines::WAYS, WAYS, WAYS_HELP, ways),
            table(
                lines::ACTIONS,
                ACTIONS,
                ACTIONS_HELP,
                with(vec![key(NEW_KEY_HELP), step()], self.of_action()),
            ),
            self.values(told, Some(("action", ACTION))),
        ]
    }
}

/// How the lines of each are told once they are there, by the columns that they have.
pub fn columns_of(parameters: &[Parameter]) -> Vec<Column> {
    let all = parameters.iter().filter(|one| {
        let is_name = one.key.starts_with("labels.") || one.key.starts_with("otherwise.");
        !is_name
    });
    let all = all.map(|one| {
        let (names, kind) = (one.names.clone(), &one.kind);
        match kind {
            ParameterKind::Number => Column::new(&one.key, names, Told::Number),
            ParameterKind::YesNo => Column::new(&one.key, names, Told::Boolean),
            ParameterKind::Choices => Column::new(&one.key, names, Told::Text).many(),
            _ => Column::new(&one.key, names, Told::Text),
        }
    });
    let mut all: Vec<_> = all.collect();
    let has = |prefix: &str| parameters.iter().any(|one| one.key.starts_with(prefix));
    if has("otherwise.") {
        all.push(Column::new("otherwise", OTHERWISE, Told::Labels));
    }
    all
}

/// The names in all their languages, under a single column.
pub fn told_line(line: &Given) -> Given {
    let mut told = Given::new();
    for (name, value) in line {
        match name.split_once('.') {
            Some((prefix, language)) => {
                let all = told.entry(prefix).or_insert_with(|| json!({}));
                if let Some(all) = all.as_object_mut() {
                    all.insert(language.to_owned(), value.clone());
                }
            }
            None => {
                told.insert(name.clone(), value.clone());
            }
        }
    }
    if let Some(name) = told.remove("labels") {
        told.insert("name".to_owned(), name);
    }
    told
}

// ---- Opening one

pub fn section(key: &str, names: Names, columns: Vec<Column>, lines: Vec<Line>) -> Section {
    let total = i64::try_from(lines.len()).unwrap_or(i64::MAX);
    Section {
        key: key.to_owned(),
        names: names.into(),
        table: Table {
            object: None,
            columns,
            lines: Lines { lines, total },
        },
        opens: false,
        on_request: false,
    }
}

impl Board {
    /// One of the tables. `of`: only what is there. What opens a line is what it is a case of
    /// when there is a single one.
    fn section(
        &self,
        workflow: &Workflow,
        (table, names): (&str, Names),
        of: &dyn Fn(&Given) -> bool,
    ) -> Section {
        let whole = lines::told_as_lines(&workflow.definition);
        let kind = match table {
            lines::STARTS => Some(Of::Start),
            lines::STEPS => Some(Of::Step),
            lines::WAYS => Some(Of::Case),
            lines::ACTIONS => Some(Of::Action),
            _ => None,
        };
        let inside = inside(&workflow.definition);
        let found = lines_of(&whole, table).into_iter().filter(|line| of(line));
        let found = found.map(|line| {
            let id = kind.zip(text(&line, KEY_KEY));
            let mut told = told_line(&line);
            if table != lines::STEPS {
                let key = text(&line, KEY_KEY);
                let mut all = inside.iter();
                let it = all.find(|(of, one, _)| Some(*of) == kind && Some(one.as_str()) == key);
                if let Some((_, _, at)) = it {
                    told.insert("name".to_owned(), json!(self.name_of(workflow, at)));
                }
            }
            Line {
                id: id.map(|(kind, key)| id_of(kind, workflow.id, key)),
                values: told,
            }
        });
        let found: Vec<Line> = found.collect();
        let asked = self.tables(None).into_iter().find(|one| one.key == table);
        let asked = asked.map(|one| one.columns).unwrap_or_default();
        let mut columns = columns_of(&asked);
        if kind.is_some() {
            columns.insert(0, Column::new("name", NAME, Told::Labels));
        }
        let section = section(table, names, columns, found);
        match kind {
            Some(_) => section.opening(),
            None => section,
        }
    }
}

/// What can happen at the steps, each with its cases: those are in [`lines::WAYS`].
fn events(board: &Board, workflow: &Workflow, place: Option<usize>) -> Section {
    let all = inside(&workflow.definition).into_iter();
    let all = all.filter_map(|(kind, key, at)| {
        let At::Event(step, _, ranks) = &at else {
            return None;
        };
        let values = json!({
            "name": board.name_of(workflow, &at),
            KEY_KEY: key,
            "step": workflow.definition.steps[*step].key,
            "cases": ranks.len(),
        });
        place.is_none_or(|place| place == *step).then(|| Line {
            id: Some(id_of(kind, workflow.id, &key)),
            values: values.as_object().cloned().unwrap_or_default(),
        })
    });
    let columns = vec![
        Column::new("name", NAME, Told::Labels),
        Column::new(KEY_KEY, KEY, Told::Text),
        Column::new("step", STEP, Told::Text),
        Column::new("cases", CASES, Told::Number),
    ];
    section("events", WAYS, columns, all.collect()).opening()
}

pub async fn detail(tx: &mut TenantTx, element: &Element) -> Result<Option<Detail>> {
    let Some(Spot { workflow, at }) = spot_of(tx, element).await? else {
        return Ok(None);
    };
    let board = Board::of(tx, &workflow).await?;
    let all = [
        (lines::STARTS, STARTS),
        (lines::STEPS, STEPS),
        (lines::WAYS, CASES),
        (lines::ACTIONS, ACTIONS),
        (lines::VALUES, VALUES),
    ];
    if let At::Workflow = at {
        let count = in_progress(tx, &workflow).await?.map(|all| {
            let all = all.into_iter().map(|one| one.records);
            all.sum::<i64>()
        });
        let object = name_among(&board.objects, &workflow.object);
        let values = json!({
            "object": { "key": workflow.object, "labels": object },
            "version": workflow.version,
            "multiple": workflow.definition.multiple,
            "in_progress": count,
        });
        let sections = all.map(|one| board.section(&workflow, one, &|_| true));
        let mut sections = Vec::from(sections);
        sections.insert(2, events(&board, &workflow, None));
        return Ok(Some(Detail {
            columns: vec![
                Column::new(OBJECT_KEY, ABOUT, Told::Named),
                Column::new("version", VERSION, Told::Number),
                Column::new(MULTIPLE_KEY, MULTIPLE, Told::Boolean),
                Column::new("in_progress", IN_PROGRESS, Told::Number),
            ],
            values: values.as_object().cloned().unwrap_or_default(),
            sections,
            ..Detail::default()
        }));
    }
    let (_, line) = line_at(&workflow.definition, &at);
    let mut values = told_line(&line);
    for told in ["name", KEY_KEY] {
        values.remove(told);
    }
    let named = json!({ "key": workflow.key, "labels": workflow.labels });
    values.insert("workflow".to_owned(), named);
    let of_it = board.parameters_at(&at);
    let mut columns = vec![Column::new("workflow", WORKFLOW, Told::Named)];
    if values.contains_key("step") {
        columns.push(Column::new("step", STEP, Told::Text));
    }
    columns.extend(columns_of(&of_it));
    // An event of a step only tells what its cases share.
    let known: Vec<_> = columns.iter().map(|one| one.key.clone()).collect();
    values.retain(|key, _| known.contains(key));
    let step = match &at {
        At::Step(place) => Some(&workflow.definition.steps[*place].key),
        _ => None,
    };
    let in_step = |line: &Given| text(line, "step") == step.map(String::as_str);
    let sections = match &at {
        At::Step(place) => vec![
            events(&board, &workflow, Some(*place)),
            board.section(&workflow, all[2], &in_step),
            board.section(&workflow, all[3], &in_step),
        ],
        At::Event(place, name, ranks) => {
            let step = &workflow.definition.steps[*place].key;
            let ranks = 0..ranks.len();
            let keys: Vec<_> = ranks
                .map(|rank| lines::case_key(step, name, rank))
                .collect();
            let is = |line: &Given| {
                text(line, KEY_KEY).is_some_and(|key| keys.iter().any(|one| one == key))
            };
            vec![board.section(&workflow, all[2], &is)]
        }
        At::Action(place, moment, rank) => {
            let key = &workflow.definition.steps[*place].list(*moment)[*rank].key;
            let is = |line: &Given| text(line, "action") == Some(key.as_str());
            vec![board.section(&workflow, all[4], &is)]
        }
        _ => Vec::new(),
    };
    Ok(Some(Detail {
        columns,
        values,
        sections,
        rows: vec![(WORKFLOWS, workflow.id)],
    }))
}

/// None for whoever does not see these records.
async fn in_progress(
    tx: &mut TenantTx,
    workflow: &Workflow,
) -> Result<Option<Vec<following::InProgress>>> {
    let records = tx.records().await?;
    let mut records = records.iter();
    let record = records.find(|one| one.object.name == workflow.object);
    if !record.is_some_and(|one| tx.allows(one.table.read)) {
        return Ok(None);
    }
    let mut all = following::in_progress(tx).await?;
    Ok(Some(all.remove(&workflow.id).unwrap_or_default()))
}

/// The line of something, and its table. An event of a step has that of its first case.
fn line_at(definition: &Definition, at: &At) -> (&'static str, Given) {
    let case = |place: usize, name: &str, ranks: &[usize], rank: usize| {
        let step = &definition.steps[place];
        let key = lines::case_key(&step.key, name, rank);
        lines::way_line(step, (&key, name), &step.transitions[ranks[rank]])
    };
    match at {
        At::Workflow => ("", Given::new()),
        At::Start(rank) => {
            let line = lines::start_line(*rank, &definition.starts[*rank]);
            (lines::STARTS, line)
        }
        At::Step(place) => (lines::STEPS, lines::step_line(&definition.steps[*place])),
        At::Event(place, name, ranks) => (lines::WAYS, case(*place, name, ranks, 0)),
        At::Case(place, name, ranks, rank) => (lines::WAYS, case(*place, name, ranks, *rank)),
        At::Action(place, moment, rank) => {
            let step = &definition.steps[*place];
            let action = &step.list(*moment)[*rank];
            (
                lines::ACTIONS,
                lines::action_line(&step.key, *moment, action),
            )
        }
    }
}

// ---- What can be done

pub async fn deeds(tx: &mut TenantTx, site: &Site) -> Result<Vec<Deed>> {
    let lock = module_lock(tx).await?;
    let is_allowed = tx.context().allows(CREATE_MODULES);
    let deed = |key: &str, names: Names, off: Option<&Error>| Deed {
        is_allowed,
        off: lock.as_ref().or(off).map(|off| Error::conflict(off.told())),
        ..Deed::new(key, names, None)
    };
    if let Site::Module { id, key } = site {
        let modules = crm_schemas::every_module(tx).await?;
        let mut modules = modules.iter();
        let is_open = modules.any(|one| one.id == *id && one.archived_at.is_none());
        let all =
            (is_open && key != BASE).then(|| deed(ADD_A_WORKFLOW, WorkflowDeed::Add.names(), None));
        return Ok(all.into_iter().collect());
    }
    let Some(Spot { workflow, at }) = spot(tx, site).await? else {
        return Ok(Vec::new());
    };
    let update = deed(UPDATE, ModuleAction::Update.names(), None);
    let definition = &workflow.definition;
    let only = |why: Reason, is: bool| is.then(|| Error::conflict(why));
    Ok(match at {
        At::Workflow => vec![
            deed(ARRANGE_KEY, ARRANGE, None),
            deed(UPDATE, WorkflowDeed::Change.names(), None),
            deed(ADD_A_START, ADD_START, None),
            deed(ADD_A_STEP, ADD_STEP, None),
            deed(DELETE, WorkflowDeed::Delete.names(), None),
        ],
        At::Start(_) => {
            let off = only(Reason::StartMissing, definition.starts.len() == 1);
            vec![update, deed(REMOVE, REMOVE_START, off.as_ref())]
        }
        At::Step(place) => {
            let off = only(Reason::FirstStep, place == 0);
            vec![
                deed(ADD_AN_EVENT, ADD_EVENT, None),
                deed(ADD_AN_ACTION, ADD_ACTION, None),
                update,
                deed(DELETE, DELETE_STEP, off.as_ref()),
            ]
        }
        At::Event(..) => vec![
            deed(ADD_A_CASE, ADD_CASE, None),
            update,
            deed(REMOVE, REMOVE_EVENT, None),
        ],
        At::Case(_, _, ranks, _) => {
            let mut all = vec![update];
            if ranks.len() > 1 {
                all.push(deed(MOVE_KEY, MOVE, None));
            }
            all.push(deed(REMOVE, REMOVE_CASE, None));
            all
        }
        At::Action(_, moment, _) => {
            let mut all = vec![update];
            // During a step, time alone puts them in order.
            if moment != Moment::During {
                all.push(deed(MOVE_KEY, MOVE, None));
            }
            // It changes nothing.
            all.push(Deed {
                off: None,
                ..deed(TRY_KEY, TRY, None)
            });
            all.push(deed(REMOVE, REMOVE_ACTION, None));
            all
        }
    })
}

pub fn form_of(parameters: Vec<Parameter>, start: Given, version: Option<i32>) -> Form {
    Form {
        groups: crm_schemas::asked_groups(&parameters),
        parameters,
        start,
        version: version.map(|version| version.to_string()),
        ..Form::default()
    }
}

/// A help told before the first thing that is asked.
pub fn advised(mut parameters: Vec<Parameter>, advice: Names) -> Vec<Parameter> {
    if let Some(first) = parameters.first_mut() {
        let help = first.help.take();
        let mut all = vec![Labels::from(advice)];
        all.extend(help);
        first.help = Some(together(&all));
    }
    parameters
}

impl Board {
    /// What changes something that is there.
    fn parameters_at(&self, at: &At) -> Vec<Parameter> {
        match at {
            At::Workflow => {
                let mut all = crm_schemas::asked_names(&self.languages, false);
                all.push(asked(MULTIPLE_KEY, MULTIPLE, ParameterKind::YesNo));
                all
            }
            At::Start(_) => self.start(),
            At::Step(_) => self.step(),
            At::Event(..) => self.happening(self.has_buttons),
            At::Case(..) => self.case(),
            At::Action(..) => self.of_action(),
        }
    }
}

/// What something new inside asks for, and its table.
fn added(board: &Board, action: &str, at: &At) -> Option<(&'static str, Vec<Parameter>)> {
    let key = || asked(KEY_KEY, KEY, ParameterKind::Text).help(NEW_KEY_HELP);
    Some(match (action, at) {
        (ADD_A_START, At::Workflow) => (lines::STARTS, board.start()),
        (ADD_A_STEP, At::Workflow) => {
            let mut all = board.step();
            all.push(key());
            (lines::STEPS, all)
        }
        (ADD_AN_EVENT, At::Step(_)) => {
            let mut all = board.happening(false);
            all.extend(board.case());
            (lines::WAYS, all)
        }
        (ADD_A_CASE, At::Event(..)) => (lines::WAYS, board.case()),
        (ADD_AN_ACTION, At::Step(_)) => {
            let mut all = board.of_action();
            all.push(key());
            (lines::ACTIONS, all)
        }
        _ => return None,
    })
}

pub async fn form(
    tx: &mut TenantTx,
    site: &Site,
    (action, given): (&str, &Given),
) -> Result<Option<Form>> {
    if let Site::Module { key, .. } = site {
        if action != ADD_A_WORKFLOW {
            return Ok(None);
        }
        let object = text(given, OBJECT_KEY).unwrap_or_default();
        let board = Board::load(tx, key, object).await?;
        let draft = Draft::of(&Definition::default());
        let told = told_fields(tx, &board, draft, given, None).await?;
        let mut all = crm_schemas::asked_names(&board.languages, true);
        all.push(crm_schemas::asked_key(true));
        all.push(
            choice(OBJECT_KEY, ABOUT, &board.objects)
                .required()
                .help(together(&[ABOUT_HELP.into(), WITHIN_REACH.into()])),
        );
        all.push(asked(MULTIPLE_KEY, MULTIPLE, ParameterKind::YesNo));
        all.extend(board.tables(told));
        return Ok(Some(form_of(all, Given::new(), None)));
    }
    let Some(Spot { workflow, at }) = spot(tx, site).await? else {
        return Ok(None);
    };
    let board = Board::of(tx, &workflow).await?;
    let definition = &workflow.definition;
    let version = Some(workflow.version);
    if let Some((table, mut all)) = added(&board, action, &at) {
        if table == lines::ACTIONS {
            let whole = as_lines(definition, (action, &at), given);
            let told = told_fields(tx, &board, Draft::of(definition), &whole, None).await?;
            all.push(board.values(told, None));
        }
        return Ok(Some(form_of(advised(all, ONE_VERSION), Given::new(), None)));
    }
    Ok(Some(match (action, &at) {
        (ARRANGE_KEY, At::Workflow) => {
            let mut start = of_whole(&workflow);
            start.extend(lines::told_as_lines(definition));
            let told = told_fields(tx, &board, Draft::of(definition), given, None).await?;
            let mut all = board.parameters_at(&at);
            all.extend(board.tables(told));
            form_of(all, start, version)
        }
        (UPDATE, At::Workflow) => {
            let all = board.parameters_at(&at);
            form_of(all, of_whole(&workflow), version)
        }
        (UPDATE, _) => {
            let (table, mut start) = line_at(definition, &at);
            let mut all = board.parameters_at(&at);
            if let At::Action(place, moment, rank) = &at {
                let one = &definition.steps[*place].list(*moment)[*rank];
                let whole = as_lines(definition, (action, &at), given);
                let draft = Draft::of(definition);
                let told = told_fields(tx, &board, draft, &whole, Some(&one.key)).await?;
                all.push(board.values(told, None));
                let values = lines::value_lines(one).into_iter().map(|mut line| {
                    line.remove("action");
                    Value::Object(line)
                });
                start.insert(lines::VALUES.to_owned(), values.collect());
            }
            debug_assert!(!table.is_empty());
            start.retain(|key, _| all.iter().any(|one| one.key == *key));
            form_of(advised(all, ONE_VERSION), start, version)
        }
        (MOVE_KEY, At::Case(_, _, _, rank) | At::Action(_, _, rank)) => {
            let position = asked(POSITION_KEY, POSITION, ParameterKind::Number);
            let start = Given::from_iter([(POSITION_KEY.to_owned(), json!(rank + 1))]);
            let all = vec![position.required().help(POSITION_HELP)];
            form_of(advised(all, ONE_VERSION), start, version)
        }
        (TRY_KEY, At::Action(place, moment, rank)) => {
            let one = &definition.steps[*place].list(*moment)[*rank];
            try_form(tx, &board, one).await?
        }
        (DELETE, At::Workflow) => {
            let going = vec![deleting(tx, &workflow).await?];
            form_of(
                confirmed(&going).into_iter().collect(),
                Given::new(),
                version,
            )
        }
        (DELETE, At::Step(place)) => {
            let going = leading_to(definition, *place);
            form_of(
                confirmed(&going).into_iter().collect(),
                Given::new(),
                version,
            )
        }
        (REMOVE, _) => form_of(Vec::new(), Given::new(), version),
        _ => return Ok(None),
    }))
}

fn of_whole(workflow: &Workflow) -> Given {
    let mut all: Given = crm_schemas::labels_told(&workflow.labels).collect();
    let multiple = json!(workflow.definition.multiple);
    all.insert(MULTIPLE_KEY.to_owned(), multiple);
    all
}

/// What people agree with before the workflow goes away.
async fn deleting(tx: &mut TenantTx, workflow: &Workflow) -> Result<Labels> {
    let all = in_progress(tx, workflow).await?;
    let count = all.map(|all| all.into_iter().map(|one| one.records).sum::<i64>());
    let count = count.map_or_else(|| "?".to_owned(), |count| count.to_string());
    Ok(Labels::in_each(|language| {
        DELETES_IN_PROGRESS.get(language).replace("{count}", &count)
    }))
}

/// The same for a step that others lead to.
fn leading_to(definition: &Definition, place: usize) -> Vec<Labels> {
    let Some(gone) = definition.steps.get(place) else {
        return Vec::new();
    };
    let others = definition.steps.iter().filter(|one| one.key != gone.key);
    let from = others.filter(|one| one.next().any(|key| key == gone.key));
    let from: Vec<Labels> = from.map(|one| one.labels.clone()).collect();
    (!from.is_empty())
        .then(|| naming(DELETES_STEP, &from))
        .into_iter()
        .collect()
}

pub async fn confirmation(tx: &mut TenantTx, site: &Site, action: &str) -> Result<Option<Labels>> {
    if action != DELETE {
        return Ok(None);
    }
    Ok(match spot(tx, site).await? {
        Some(Spot { workflow, at }) => match at {
            At::Workflow => Some(deleting(tx, &workflow).await?),
            At::Step(place) => leading_to(&workflow.definition, place).into_iter().next(),
            _ => None,
        },
        None => None,
    })
}

/// What is said of a single thing, as the lines of a whole workflow.
fn as_lines(definition: &Definition, (action, at): (&str, &At), given: &Given) -> Given {
    let mut line = given.clone();
    let values = line.remove(lines::VALUES);
    let (table, there) = line_at(definition, at);
    let mut set = |name: &str, value: Value| {
        line.insert(name.to_owned(), value);
    };
    let key = there.get(KEY_KEY).cloned().unwrap_or_default();
    let (table, of_action) = match (action, at) {
        (ADD_A_START, _) => (lines::STARTS, None),
        (ADD_A_STEP, _) => (lines::STEPS, None),
        (ADD_AN_EVENT, _) => {
            set("step", key);
            (lines::WAYS, None)
        }
        (ADD_A_CASE, _) => {
            for name in ["step", "button", "event"] {
                if let Some(value) = there.get(name).filter(|value| !value.is_null()) {
                    set(name, value.clone());
                }
            }
            (lines::WAYS, None)
        }
        (ADD_AN_ACTION, _) => {
            set("step", key);
            (lines::ACTIONS, None)
        }
        _ => {
            set(KEY_KEY, key.clone());
            (table, Some(key))
        }
    };
    let mut whole = Given::from_iter([(table.to_owned(), json!([line]))]);
    if let Some(Value::Array(mut values)) = values {
        for line in values.iter_mut().filter_map(Value::as_object_mut) {
            // That of a new one is only known later: see [`with_key`].
            if let Some(key) = &of_action {
                line.insert("action".to_owned(), key.clone());
            }
        }
        whole.insert(lines::VALUES.to_owned(), Value::Array(values));
    }
    whole
}

/// Gives the values of a new action its key, that it got from what it does.
fn with_key(whole: &mut Given, draft: &Draft) {
    let Some(key) = draft.said_actions().next() else {
        return;
    };
    let values = whole.get_mut(lines::VALUES).and_then(Value::as_array_mut);
    for line in values
        .into_iter()
        .flatten()
        .filter_map(Value::as_object_mut)
    {
        let key = json!(key);
        line.entry("action").or_insert(key);
    }
}

/// What each field of the actions that are talked about takes, and where it can come from.
async fn told_fields(
    tx: &mut TenantTx,
    board: &Board,
    mut draft: Draft,
    given: &Given,
    always: Option<&str>,
) -> Result<Option<Labels>> {
    if board.object.is_empty() {
        return Ok(None);
    }
    let about = board.about();
    draft.say(given, &about);
    let mut keys: Vec<String> = draft.said_actions().map(str::to_owned).collect();
    let values = lines_of(given, lines::VALUES);
    let of_values = values.iter().filter_map(|line| text(line, "action"));
    keys.extend(of_values.chain(always).map(str::to_owned));
    told_of(tx, board, &draft.definition, &keys).await
}

/// The same for the actions with these keys.
pub async fn told_of(
    tx: &mut TenantTx,
    board: &Board,
    definition: &Definition,
    keys: &[String],
) -> Result<Option<Labels>> {
    let about = board.about();
    let mut checks = Checks::new(tx, &board.catalogue, &board.object, definition).await?;
    let mut all = Vec::new();
    for (_, spot, action) in definition.actions() {
        if !keys.contains(&action.key) {
            continue;
        }
        let mut action = action.clone();
        let Some(fields) = lines::fields_of(tx, &mut action, &about).await? else {
            continue;
        };
        let mut told = Vec::new();
        for field in fields {
            let sources = checks.sources_for(tx, spot, &field).await?;
            told.push((field, sources));
        }
        all.push(Labels::in_each(|language| {
            let fields = told.iter();
            let fields = fields.map(|(field, sources)| field_told(field, sources, language));
            let fields: Vec<_> = fields.collect();
            format!("{} : {}.", action.key, fields.join(" ; "))
        }));
    }
    Ok((!all.is_empty()).then(|| together(&all)))
}

/// « extended.due (Échéance, date, obligatoire) : value, days, source = record.extended.day ».
fn field_told(field: &crm_services::Field, sources: &[String], language: Language) -> String {
    let kind = json!(field.kind);
    let mut about = vec![
        said(&field.labels, language),
        kind.as_str().unwrap_or_default().to_owned(),
    ];
    about.extend(field.object.clone());
    about.extend(field.list.clone());
    if !field.choices.is_empty() {
        let choices: Vec<_> = field.choices.iter().map(|one| one.key.as_str()).collect();
        about.push(choices.join("/"));
    }
    if field.required {
        about.push(REQUIRED.get(language).to_owned());
    }
    let mut ways = Vec::new();
    if !matches!(
        field.kind,
        FieldKind::Record
            | FieldKind::Member
            | FieldKind::Team
            | FieldKind::Group
            | FieldKind::Any
            | FieldKind::File
    ) {
        ways.push("value".to_owned());
    }
    if field.kind == FieldKind::Text && !field.multiple {
        ways.push("text".to_owned());
    }
    if field.kind == FieldKind::Date {
        ways.push("days".to_owned());
    }
    if !sources.is_empty() {
        ways.push(format!("source = {}", sources.join(" | ")));
    }
    format!("{} ({}) : {}", field.key, about.join(", "), ways.join(", "))
}

// ---- Doing it

pub async fn build(
    tx: &mut TenantTx,
    site: &Site,
    (action, values): (&str, &Given),
) -> Result<Option<Built>> {
    if let Site::Module { key, .. } = site {
        return match action {
            ADD_A_WORKFLOW => {
                crm_schemas::enter_module(tx).await?;
                create(tx, key, values).await.map(Some)
            }
            _ => Ok(None),
        };
    }
    let Some(Spot { workflow, at }) = spot(tx, site).await? else {
        return Ok(None);
    };
    if let (TRY_KEY, At::Action(place, moment, rank)) = (action, &at) {
        let step = &workflow.definition.steps[*place];
        let Site::Element(element) = site else {
            return Ok(None);
        };
        let of = (&workflow, step, &step.list(*moment)[*rank]);
        return try_text(tx, element.id, of, values).await.map(Some);
    }
    let known = [
        ARRANGE_KEY,
        UPDATE,
        DELETE,
        REMOVE,
        MOVE_KEY,
        ADD_A_START,
        ADD_A_STEP,
        ADD_AN_EVENT,
        ADD_A_CASE,
        ADD_AN_ACTION,
    ];
    if !known.contains(&action) {
        return Ok(None);
    }
    // Nobody saves it between what is read and what is done.
    crm_schemas::enter_module(tx).await?;
    change(tx, workflow, (action, &at), values).await
}

/// What is refused in a form that has a single thing: `steps[0].expires_to` is `expires_to`.
fn on_its_own(field: &str) -> &str {
    for table in [lines::STARTS, lines::STEPS, lines::WAYS, lines::ACTIONS] {
        let rest = field.strip_prefix(table);
        if let Some(rest) = rest.and_then(|rest| rest.strip_prefix("[0].")) {
            return rest;
        }
    }
    field
}

fn range(count: usize, given: &Given) -> Result<usize> {
    let position = given.get(POSITION_KEY).and_then(Value::as_f64);
    let found = (1..=count).find(|one| json!(one).as_f64() == position);
    let max = i64::try_from(count).unwrap_or(i64::MAX);
    let wrong = || Error::invalid(Common::OutOfRange { min: 1, max }).on(POSITION_KEY);
    found.map(|one| one - 1).ok_or_else(wrong)
}

async fn create(tx: &mut TenantTx, module: &str, values: &Given) -> Result<Built> {
    let object = text(values, OBJECT_KEY).unwrap_or_default().to_owned();
    let labels = lines::names_in(values);
    let key = crm_schemas::object_key(labels.get(Language::En).unwrap_or_default());
    let board = Board::load(tx, module, &object).await?;
    let mut draft = Draft::of(&Definition::default());
    draft.say(values, &board.about());
    draft.fill(tx, values, &board.about()).await?;
    let wrong = refused(tx, (module, &object), &mut draft, (&labels, None)).await?;
    if !wrong.is_empty() {
        return Ok(Built::Wrong(wrong));
    }
    let parts = parts(&Definition::default(), &draft);
    let input = WorkflowInput {
        key,
        labels,
        object,
        definition: draft.definition,
        places: Default::default(),
    };
    let made = store::create(tx, module.to_owned(), input).await?;
    Ok(Built::Done {
        id: made.id,
        parts: Some(parts),
        note: Some(version_note(made.version)),
    })
}

fn version_note(version: i32) -> Labels {
    let version = version.to_string();
    Labels::in_each(|language| IS_VERSION.get(language).replace("{version}", &version))
}

async fn change(
    tx: &mut TenantTx,
    workflow: Workflow,
    (action, at): (&str, &At),
    values: &Given,
) -> Result<Option<Built>> {
    let before = &workflow.definition;
    let mut labels = workflow.labels.clone();
    let mut draft = Draft::of(before);
    let board = Board::of(tx, &workflow).await?;
    let about = board.about();
    let is_whole = matches!(at, At::Workflow) && matches!(action, ARRANGE_KEY | UPDATE);
    // What was there, or is there from now on.
    let mut made = None;
    match (action, at) {
        (DELETE, At::Workflow) => {
            let going = [deleting(tx, &workflow).await?];
            if let Some(wrong) = check_confirmed(&going, values) {
                return Ok(Some(wrong));
            }
            store::delete(tx, &workflow.module, &workflow.key).await?;
            return Ok(Some(Built::Done {
                id: workflow.id,
                parts: None,
                note: Some(going[0].clone()),
            }));
        }
        _ if is_whole => {
            lines::relabel(&mut labels, values, "labels");
            draft.say(values, &about);
            draft.fill(tx, values, &about).await?;
        }
        (MOVE_KEY, At::Case(place, _, ranks, rank)) => {
            let to = range(ranks.len(), values)?;
            let ways = &mut draft.definition.steps[*place].transitions;
            let mut order: Vec<_> = ranks.iter().map(|rank| ways[*rank].clone()).collect();
            let moved = order.remove(*rank);
            order.insert(to, moved);
            for (rank, way) in ranks.iter().zip(order) {
                ways[*rank] = way;
            }
        }
        (MOVE_KEY, At::Action(place, moment, rank)) => {
            let all = draft.definition.steps[*place].list_mut(*moment);
            let to = range(all.len(), values)?;
            let moved = all.remove(*rank);
            all.insert(to, moved);
        }
        (REMOVE | DELETE, _) => {
            if let (DELETE, At::Step(place)) = (action, at) {
                if *place == 0 {
                    return Err(Error::conflict(Reason::FirstStep));
                }
                if let Some(wrong) = check_confirmed(&leading_to(before, *place), values) {
                    return Ok(Some(wrong));
                }
            }
            take_away(&mut draft.definition, at);
            // Nothing is where it was.
            draft = Draft::of(&draft.definition);
        }
        _ => {
            if let Some(wrong) = key_taken(before, action, values) {
                return Ok(Some(Built::Wrong(vec![wrong])));
            }
            let mut whole = as_lines(before, (action, at), values);
            draft.say(&whole, &about);
            with_key(&mut whole, &draft);
            draft.fill(tx, &whole, &about).await?;
            made = draft.only_one();
        }
    }
    let on = (workflow.module.as_str(), workflow.object.as_str());
    let mut wrong = refused(tx, on, &mut draft, (&labels, Some(workflow.id))).await?;
    if !wrong.is_empty() {
        if !is_whole {
            for one in &mut wrong {
                one.field = on_its_own(&one.field).to_owned();
            }
        }
        return Ok(Some(Built::Wrong(wrong)));
    }
    let became = parts(before, &draft);
    let kept = still_there(before, values);
    let input = WorkflowUpdate {
        version: workflow.version,
        labels,
        definition: draft.definition.clone(),
        places: None,
    };
    let saved = store::update(tx, (&workflow.module, &workflow.key), input).await?;
    let mut note = Vec::new();
    if saved.version == workflow.version {
        note.push(UNCHANGED.into());
    } else {
        note.push(version_note(saved.version));
        let all = in_progress(tx, &saved).await?.unwrap_or_default();
        let older = all.iter().filter(|one| one.version < saved.version);
        let older: i64 = older.map(|one| one.records).sum();
        if older > 0 {
            let count = older.to_string();
            note.push(Labels::in_each(|language| {
                FINISH_THERE.get(language).replace("{count}", &count)
            }));
        }
    }
    if action == ARRANGE_KEY && !kept.is_empty() {
        note.push(naming(STILL_THERE, &kept));
    }
    let now = match made {
        Some((table, key)) => Some(named(table, key, (action, at))),
        None => left(before, (action, at), values)?,
    };
    let all = inside(&saved.definition);
    let now = now.filter(|(kind, key)| all.iter().any(|(of, one, _)| of == kind && one == key));
    let id = now.map_or(saved.id, |(kind, key)| id_of(kind, saved.id, &key));
    Ok(Some(Built::Done {
        id,
        parts: is_whole.then_some(became),
        note: Some(together(&note)),
    }))
}

/// A new thing does not take the key of another: that would change this one.
fn key_taken(definition: &Definition, action: &str, values: &Given) -> Option<Wrong> {
    let key = text(values, KEY_KEY)?.to_owned();
    let reason = match action {
        ADD_A_STEP if definition.step(&key).is_some() => Reason::StepKeyTaken { key },
        ADD_AN_ACTION if definition.actions().any(|(.., one)| one.key == key) => {
            Reason::ActionKeyTaken { key }
        }
        _ => return None,
    };
    Some(Wrong {
        field: KEY_KEY.to_owned(),
        error: Error::conflict(reason),
    })
}

fn take_away(definition: &mut Definition, at: &At) {
    match at {
        At::Workflow => {}
        At::Start(rank) => drop(definition.starts.remove(*rank)),
        At::Step(place) => {
            let gone = definition.steps.remove(*place).key;
            for step in &mut definition.steps {
                step.transitions.retain(|way| way.to != gone);
                step.expiration = step.expiration.take().filter(|one| one.to != gone);
            }
        }
        At::Event(place, _, ranks) => {
            for rank in ranks.iter().rev() {
                definition.steps[*place].transitions.remove(*rank);
            }
        }
        At::Case(place, _, ranks, rank) => {
            drop(definition.steps[*place].transitions.remove(ranks[*rank]));
        }
        At::Action(place, moment, rank) => {
            drop(definition.steps[*place].list_mut(*moment).remove(*rank));
        }
    }
}

/// Everything that is refused, where it was said. What is saved then is what was checked.
async fn refused(
    tx: &mut TenantTx,
    (module, object): (&str, &str),
    draft: &mut Draft,
    (labels, id): (&Labels, Option<Uuid>),
) -> Result<Vec<Wrong>> {
    let reference = culture::reference(tx).await?.language();
    let mut names = Wrongs::default();
    let kept = labels.clone().validated("labels", reference);
    if let Some(labels) = names.keep(kept)? {
        names.keep(store::check_names(tx, module, &labels, id).await)?;
    }
    if id.is_none() {
        let key = crm_schemas::object_key(labels.get(Language::En).unwrap_or_default());
        names.keep(check_key(&key).map_err(|error| error.on(KEY_KEY)))?;
    }
    let mut cleaned = Wrongs::default();
    let definition = draft.definition.clone().cleaned(reference, &mut cleaned);
    let mut all = Wrongs::default();
    for one in cleaned.all() {
        all.add(one.within("definition"));
    }
    store::find_lost(tx, module, (object, &definition), &mut all).await?;
    let mut wrong = std::mem::take(&mut draft.wrong);
    let found = names.all().into_iter().chain(all.all());
    for error in found {
        let field = draft.told_at(error.field().unwrap_or_default());
        if !wrong.iter().any(|one| one.field == field) {
            wrong.push(Wrong { field, error });
        }
    }
    draft.definition = definition;
    Ok(wrong)
}

/// What became of each thing inside, by key.
fn parts(before: &Definition, draft: &Draft) -> Parts {
    let keyed = |definition: &Definition| -> BTreeMap<String, Given> {
        let whole = lines::told_as_lines(definition);
        let tables = [lines::STARTS, lines::STEPS, lines::WAYS, lines::ACTIONS];
        let values = lines_of(&whole, lines::VALUES);
        let all = tables.into_iter().flat_map(|table| {
            let all = lines_of(&whole, table).into_iter();
            all.map(move |line| (table, line))
        });
        let all = all.filter_map(|(table, mut line)| {
            let key = line.remove(KEY_KEY)?.as_str()?.to_owned();
            if table == lines::ACTIONS {
                let own = values
                    .iter()
                    .filter(|one| text(one, "action") == Some(&key));
                let own: Vec<_> = own.cloned().collect();
                line.insert(lines::VALUES.to_owned(), json!(own));
            }
            // A step and an action can have the same key.
            Some((format!("{table}.{key}"), line))
        });
        all.collect()
    };
    let (mut was, is) = (keyed(before), keyed(&draft.definition));
    let former = draft.former_ways();
    let mut parts = Parts::default();
    for (key, line) in is {
        let old = former.get(&key).unwrap_or(&key);
        let list = match was.remove(old) {
            None => &mut parts.added,
            Some(old) if alike(&old, &line) => &mut parts.kept,
            Some(_) => &mut parts.changed,
        };
        list.push(key);
    }
    parts.removed = was.into_keys().collect();
    parts
}

/// The key of a button comes and goes with its cases.
fn alike(one: &Given, other: &Given) -> bool {
    let without = |line: &Given| {
        let mut line = line.clone();
        line.remove("button");
        line
    };
    without(one) == without(other)
}

/// The steps and the actions that were not given.
fn still_there(before: &Definition, values: &Given) -> Vec<Labels> {
    let given = |table: &str, key: &str| {
        let lines = lines_of(values, table);
        lines.iter().any(|line| text(line, KEY_KEY) == Some(key))
    };
    // Nothing is left out of a list that is not there at all.
    let has = |table: &str| values.get(table).is_some_and(|value| !value.is_null());
    let steps = before
        .steps
        .iter()
        .filter(|one| has(lines::STEPS) && !given(lines::STEPS, &one.key));
    let steps = steps.map(|one| {
        Labels::in_each(|language| format!("{} ({})", said(&one.labels, language), one.key))
    });
    let actions = before
        .actions()
        .filter(|(.., one)| has(lines::ACTIONS) && !given(lines::ACTIONS, &one.key));
    let actions = actions.map(|(.., one)| Labels::in_every_language(&one.key));
    steps.chain(actions).collect()
}

/// What was just made or changed, by its line.
fn named(table: &str, key: String, (action, at): (&str, &At)) -> (Of, String) {
    let is_event = matches!(at, At::Step(_) | At::Event(..)) && action != ADD_A_CASE;
    match table {
        lines::STARTS => (Of::Start, key),
        lines::STEPS => (Of::Step, key),
        lines::ACTIONS => (Of::Action, key),
        _ if !is_event => (Of::Case, key),
        // That of its first case, without its rank.
        _ => match key.rsplit_once('/') {
            Some((key, _)) => (Of::StepEvent, key.to_owned()),
            None => (Of::StepEvent, key),
        },
    }
}

/// Where what moved is now, or what had what went away.
fn left(
    before: &Definition,
    (action, at): (&str, &At),
    values: &Given,
) -> Result<Option<(Of, String)>> {
    let step = |place: &usize| before.steps[*place].key.clone();
    Ok(match (action, at) {
        (MOVE_KEY, At::Case(place, name, ranks, _)) => {
            let to = range(ranks.len(), values)?;
            Some((Of::Case, lines::case_key(&step(place), name, to)))
        }
        (MOVE_KEY, At::Action(place, moment, rank)) => {
            let key = &before.steps[*place].list(*moment)[*rank].key;
            Some((Of::Action, key.clone()))
        }
        (_, At::Case(place, name, ranks, _)) if ranks.len() > 1 => {
            let key = lines::happening_key(&step(place), name);
            Some((Of::StepEvent, key))
        }
        (_, At::Case(place, ..) | At::Event(place, ..) | At::Action(place, ..)) => {
            Some((Of::Step, step(place)))
        }
        _ => None,
    })
}

// ---- Trying a text

async fn try_form(tx: &mut TenantTx, board: &Board, action: &Made) -> Result<Form> {
    let mut one = action.clone();
    let fields = lines::fields_of(tx, &mut one, &board.about()).await?;
    let fields = fields.unwrap_or_default().into_iter();
    let fields = fields.filter(|one| one.kind == FieldKind::Text && !one.multiple);
    let choices: Vec<_> = fields
        .map(|one| ParameterChoice::new(one.key, one.labels))
        .collect();
    let all = vec![
        asked("field", FIELD, ParameterKind::Choice)
            .choices(choices)
            .required(),
        asked("text", TEXT, ParameterKind::LongText)
            .help(together(&[TRY_TEXT_HELP.into(), board.holes()])),
    ];
    let mut record = Asked::new(RECORD_KEY, EXAMPLE, AskedKind::Record);
    record.required = true;
    record.object = Some(board.object.clone());
    Ok(Form {
        fields: vec![record],
        ..form_of(all, Given::new(), None)
    })
}

/// What a text gives on a record. What the person does not see is said to be so.
async fn try_text(
    tx: &mut TenantTx,
    id: Uuid,
    (workflow, step, action): (&Workflow, &Step, &Made),
    values: &Given,
) -> Result<Built> {
    let field =
        text(values, "field").ok_or_else(|| Error::invalid(Common::Required).on("field"))?;
    let fill = match text(values, "text") {
        Some(typed) => {
            let text = crm_filling::texts::read(typed).map_err(|error| error.on("text"))?;
            Fill::Text { text }
        }
        None => match action.values.get(field) {
            Some(fill @ (Fill::Text { .. } | Fill::Cases { .. })) => fill.clone(),
            _ => return Err(Error::invalid(Common::Required).on("text")),
        },
    };
    let record = text(values, RECORD_KEY).and_then(|id| id.parse().ok());
    let record = record.ok_or_else(|| Error::invalid(Common::Required).on(RECORD_KEY))?;
    let input = ComposeInput {
        fill,
        step: step.labels.clone(),
        into: Some(Target {
            service: action.service.clone(),
            context: action.context.clone(),
            field: field.to_owned(),
        }),
    };
    let told = composing::compose(tx, &workflow.object, record, input).await;
    let told = told.map_err(|error| match error.field() {
        Some(_) => error.on("text"),
        None => error,
    })?;
    let result = Labels::in_each(|language| {
        let parts = told.parts.iter().map(|part| match part {
            Written::Text(text) => text.clone(),
            Written::Unknown(one) => {
                let why = match one.why {
                    Why::Later => LATER,
                    Why::Hidden => HIDDEN,
                };
                format!("[{} : {}]", one.source, why.get(language))
            }
        });
        parts.collect()
    });
    let mut values = Given::from_iter([("result".to_owned(), json!(result))]);
    let mut columns = vec![Column::new("result", RESULT, Told::Labels)];
    if let Some(refused) = told.refused {
        values.insert("refused".to_owned(), refused);
        columns.push(Column::new("refused", REFUSED, Told::Raw));
    }
    let line = Line { id: None, values };
    let lines = Lines {
        lines: vec![line],
        total: 1,
    };
    Ok(Built::Tried {
        id,
        shown: Some(Table {
            object: None,
            columns,
            lines,
        }),
        note: (!told.unsure.is_empty()).then(|| UNSURE.into()),
    })
}
