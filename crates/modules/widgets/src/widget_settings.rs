//! The settings of a widget, one by one: what its grid asks on the screen, and what a program
//! gives. Each component tells what it takes, and nothing here knows any of them: one that is
//! added is asked for with its own settings.

use crm_filling::copies::{self, SourceView};
use crm_filling::texts;
use crm_guards::{Catalogue, Kind};
use crm_kernel::auth::{self, RoleName};
use crm_kernel::building::Parts;
use crm_kernel::culture::{self, Labels, Language, Names};
use crm_kernel::parameters::{Parameter, ParameterChoice, ParameterGroup, ParameterKind};
use crm_kernel::{Result, TenantTx, conditions, fields};
use crm_schemas::{Field, FieldType};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::button::{Button, Given as Sends};
use crate::check::{self, MAX_STEPS, MIN_STEPS};
use crate::component::{Accepted, Component, Place, Reading};
use crate::model::{Adds, Calculation, Definition, Plug, Sort, Step, Steps};
use crate::offer::{self, Offer};
use crate::reach;
use crate::widget_words::*;

pub type Given = Map<String, Value>;

pub const DATA: &str = "data";
const WHAT: &str = "what";
const STEPS: &str = "steps";
const BUTTON: &str = "button";
const VALUES: &str = "values";
const ROLES: &str = "roles";

const GUARD: &str = "definition.guard";
const SORT: &str = "definition.sort";
const DIRECTION: &str = "definition.sort.descending";
const LIMIT: &str = "definition.limit";
const PLACES: &str = "definition.places.";
const CLICK: &str = "definition.opens";
const ADDING: &str = "definition.adds";
const SOURCE: &str = "definition.steps";
/// The steps themselves, when each has a guard.
pub const LINES: &str = "definition.steps.steps";
const ORDERED: &str = "definition.steps.in_order";
pub const EVENT: &str = "definition.button.event";
const BUTTON_GUARD: &str = "definition.button.guard";
const OTHERWISE: &str = "definition.button.otherwise";
const CONFIRM: &str = "definition.button.confirm";
const QUESTION: &str = "definition.button.question";
/// Before the key of each field of the event.
const SENDS: &str = "definition.button.values.";
/// Before the id of each role.
const ROLE: &str = "definition.button.roles.";

const ASCENDING: &str = "ascending";
const DESCENDING: &str = "descending";
const OPENING: &str = "opens";
const STAYING: &str = "nothing";
const PER_STEP: &str = "guards";
const WORDS_CODE: &str = "text";
const COUNT_CODE: &str = "count";

pub fn text<'a>(given: &'a Given, key: &str) -> Option<&'a str> {
    let text = given.get(key)?.as_str()?;
    (!text.is_empty()).then_some(text)
}

fn is_on(given: &Given, key: &str) -> bool {
    given.get(key) == Some(&json!(true))
}

/// A name in this language, or else in one that it has.
pub fn said(labels: &Labels, language: Language) -> &str {
    let own = labels.get(language).filter(|name| !name.is_empty());
    let any = || labels.iter().map(|(_, name)| name);
    own.or_else(|| any().find(|name| !name.is_empty()))
        .unwrap_or_default()
}

/// A sentence about something that has a name.
pub fn about(sentence: Names, hole: &str, name: &Labels) -> Labels {
    Labels::in_each(|language| sentence.get(language).replace(hole, said(name, language)))
}

/// What is in a place, written as a choice of a list.
pub fn code_of(plug: &Plug) -> String {
    match plug {
        Plug::Information { key } => format!("information {key}"),
        Plug::Text { .. } => WORDS_CODE.to_owned(),
        Plug::Calculation { calculation, of } => {
            let name = match calculation {
                Calculation::Count => COUNT_CODE,
                Calculation::Sum => "sum",
                Calculation::Average => "average",
            };
            match of {
                Some(of) => format!("{name} {of}"),
                None => name.to_owned(),
            }
        }
    }
}

fn plug_of(code: &str) -> Plug {
    let calculated = |calculation, of: Option<&str>| Plug::Calculation {
        calculation,
        of: of.map(str::to_owned),
    };
    match code.split_once(' ') {
        Some(("sum", of)) => calculated(Calculation::Sum, Some(of)),
        Some(("average", of)) => calculated(Calculation::Average, Some(of)),
        Some((_, key)) => Plug::Information {
            key: key.to_owned(),
        },
        None if code == COUNT_CODE => calculated(Calculation::Count, None),
        None => Plug::Text {
            labels: Labels::default(),
        },
    }
}

/// What it is called.
pub fn name_of(plug: &Plug, offers: &[Offer]) -> Labels {
    let named = |key: &str| match offer::find(offers, key) {
        Ok(offer) => offer.labels.clone(),
        Err(_) => Labels::in_every_language(key),
    };
    match plug {
        Plug::Information { key } => named(key),
        Plug::Text { labels } => labels.clone(),
        Plug::Calculation { calculation, of } => {
            let of = of.as_deref().map(named).unwrap_or_default();
            match calculation {
                Calculation::Count => COUNT.into(),
                Calculation::Sum => about(SUM, "{name}", &of),
                Calculation::Average => about(AVERAGE, "{name}", &of),
            }
        }
    }
}

/// Whether it only means something for a single record.
pub fn needs_one(component: &Component) -> bool {
    let counts = |place: &Place| place.accepts.contains(&Accepted::Calculation);
    match component.reading {
        Reading::Steps | Reading::Button => true,
        Reading::One => !component.places.iter().any(counts),
        Reading::Many | Reading::Groups | Reading::Times => false,
    }
}

/// What can go in a place.
fn plugs_for(place: &Place, offers: &[Offer]) -> Vec<Plug> {
    let active = offers.iter().filter(|offer| !offer.archived);
    let suited = active
        .clone()
        .filter(|offer| Accepted::suits(place.accepts, offer));
    let mut all: Vec<_> = suited
        .map(|offer| Plug::Information {
            key: offer.key.clone(),
        })
        .collect();
    if place.accepts.contains(&Accepted::Calculation) {
        all.push(plug_of(COUNT_CODE));
        let numbers = active.filter(|offer| offer.is_counted());
        all.extend(numbers.flat_map(|offer| {
            [Calculation::Sum, Calculation::Average].map(|calculation| Plug::Calculation {
                calculation,
                of: Some(offer.key.clone()),
            })
        }));
    }
    if place.accepts.contains(&Accepted::Text) {
        all.push(plug_of(WORDS_CODE));
    }
    all
}

/// Whether what is somewhere goes in this place too.
fn fits(place: &Place, offers: &[Offer], plug: &Plug) -> bool {
    match plug {
        Plug::Information { key } => {
            let offer = offer::find(offers, key);
            offer.is_ok_and(|one| Accepted::suits(place.accepts, one))
        }
        Plug::Calculation { .. } => place.accepts.contains(&Accepted::Calculation),
        Plug::Text { .. } => place.accepts.contains(&Accepted::Text),
    }
}

/// The settings that go on meaning something in another component: the places in common.
pub fn reshaped(
    definition: &Definition,
    to: &Component,
    object: &str,
    offers: &[Offer],
) -> Definition {
    // It has a guard of its own, that tells why it waits.
    if to.reading == Reading::Button {
        return Definition {
            button: Some(definition.button.clone().unwrap_or_default()),
            ..Definition::default()
        };
    }
    let lists = to.reading == Reading::Many;
    let places = to.places.iter().filter_map(|place| {
        let plugs = definition.places.get(&place.key)?.iter();
        let plugs = plugs.filter(|plug| fits(place, offers, plug));
        let plugs: Vec<_> = plugs.take(place.most).cloned().collect();
        (!plugs.is_empty()).then(|| (place.key.clone(), plugs))
    });
    Definition {
        guard: definition.guard.clone(),
        sort: definition.sort.clone().filter(|_| lists),
        limit: definition.limit.filter(|_| lists),
        places: places.collect(),
        opens: definition.opens && to.opens,
        adds: definition.adds.clone().filter(|_| can_add(to, object)),
        steps: (to.reading == Reading::Steps).then(|| {
            definition.steps.clone().unwrap_or(Steps::Guards {
                in_order: true,
                steps: Vec::new(),
            })
        }),
        button: None,
    }
}

/// About other records: nothing of what it read is there any more.
pub fn emptied(definition: &Definition) -> Definition {
    let typed = |text: &crm_presets::Composed| texts::holes_of(text).next().is_none();
    let button = definition.button.clone().map(|button| Button {
        values: (button.values.into_iter())
            .filter(|(_, given)| match given {
                Sends::Copy { .. } => false,
                Sends::Text { text } => typed(text),
                Sends::Constant { .. } | Sends::Ask => true,
            })
            .collect(),
        question: Some(button.question).filter(typed).unwrap_or_default(),
        guard: None,
        otherwise: None,
        ..button
    });
    Definition {
        limit: definition.limit,
        opens: definition.opens,
        button,
        ..Definition::default()
    }
}

/// Whether a button can make one more of its records: see [`check::definition`].
fn can_add(component: &Component, object: &str) -> bool {
    component.reading == Reading::Many && crm_schemas::module_of(object).is_some()
}

/// What goes away between the former settings and the next ones, in words.
pub fn lost(
    before: (&Component, &Definition, &[Offer]),
    after: &Definition,
    guards: &[(String, Labels)],
) -> Vec<Labels> {
    let (component, former, offers) = before;
    let mut all = Vec::new();
    let told = |what: &Labels, which: &[Labels]| {
        Labels::in_each(|language| {
            let which: Vec<_> = which.iter().map(|one| said(one, language)).collect();
            match which.is_empty() {
                true => said(what, language).to_owned(),
                false => format!("{} ({})", said(what, language), which.join(", ")),
            }
        })
    };
    for place in &component.places {
        let plugs = former.places.get(&place.key).into_iter().flatten();
        let kept = after.places.get(&place.key);
        let gone = plugs.filter(|plug| !kept.is_some_and(|kept| kept.contains(plug)));
        let gone: Vec<_> = gone.map(|plug| name_of(plug, offers)).collect();
        if !gone.is_empty() {
            all.push(told(&place.names, &gone));
        }
    }
    if let Some(guard) = former.guard.as_ref().filter(|_| after.guard.is_none()) {
        all.push(told(&ONLY_IF.into(), &[guard_name(guards, guard)]));
    }
    if let Some(sort) = former.sort.as_ref().filter(|_| after.sort.is_none()) {
        let key = sort.information.clone();
        let by = name_of(&Plug::Information { key }, offers);
        all.push(told(&SORT_NAMES.into(), &[by]));
    }
    if let Some(limit) = former.limit.filter(|_| after.limit.is_none()) {
        let limit = Labels::in_every_language(&limit.to_string());
        all.push(told(&LIMIT_NAMES.into(), &[limit]));
    }
    if former.opens && !after.opens {
        all.push(told(&CLICK_NAMES.into(), &[OPENS.into()]));
    }
    if let Some(adds) = former.adds.as_ref().filter(|_| after.adds.is_none()) {
        all.push(told(&ADDS_NAMES.into(), std::slice::from_ref(&adds.labels)));
    }
    if former.steps != after.steps {
        match &former.steps {
            Some(Steps::Guards { steps, .. }) => {
                let steps: Vec<_> = steps.iter().map(|step| step.labels.clone()).collect();
                all.push(told(&STEPS_NAMES.into(), &steps));
            }
            Some(Steps::Choice { information }) => {
                let key = information.clone();
                let of = name_of(&Plug::Information { key }, offers);
                all.push(told(&STEPS_NAMES.into(), &[of]));
            }
            None => {}
        }
    }
    if former.button.is_some() && former.button != after.button {
        all.push(DOES_NAMES.into());
    }
    all
}

fn guard_name(guards: &[(String, Labels)], key: &str) -> Labels {
    let known = guards.iter().find(|(one, _)| one == key);
    known.map_or_else(
        || Labels::in_every_language(key),
        |(_, labels)| labels.clone(),
    )
}

/// An event that a button can send.
struct Sendable {
    target: String,
    labels: Labels,
    module: Labels,
}

/// A widget as someone is setting it, with what its settings are chosen from.
pub struct Setting<'a> {
    pub component: &'a Component,
    pub object: String,
    pub definition: Definition,
    pub offers: Vec<Offer>,
    pub guards: Vec<(String, Labels)>,
    languages: Vec<Language>,
    events: Vec<Sendable>,
    /// The fields of the chosen one, then as a program fills them in.
    fields: Vec<Field>,
    asked: Vec<fields::Field>,
    sources: Vec<SourceView>,
    holes: Vec<SourceView>,
    roles: Vec<RoleName>,
}

impl<'a> Setting<'a> {
    /// `given`: what was said since `definition`. Another event asks for what it needs.
    pub async fn load(
        tx: &mut TenantTx,
        (component, object): (&'a Component, String),
        definition: Definition,
        given: &Given,
    ) -> Result<Self> {
        let catalogue = Catalogue::load(tx).await?;
        let offers = offer::of(&catalogue, &object);
        let mut one = Self {
            component,
            definition,
            offers,
            guards: conditions::about(tx, &object).await?,
            languages: culture::languages(tx).await?,
            object,
            events: Vec::new(),
            fields: Vec::new(),
            asked: Vec::new(),
            sources: Vec::new(),
            holes: Vec::new(),
            roles: Vec::new(),
        };
        if component.reading == Reading::Button {
            one.load_button(tx, &catalogue, given).await?;
        }
        Ok(one)
    }

    async fn load_button(
        &mut self,
        tx: &mut TenantTx,
        catalogue: &Catalogue,
        given: &Given,
    ) -> Result<()> {
        let modules = crm_schemas::module_names(tx).await?;
        for event in crm_schemas::business_events(tx).await? {
            let target = event.target();
            if reach::allows(tx, &self.object, &self.component.key, Some(&target)).await? {
                self.events.push(Sendable {
                    target,
                    labels: event.labels,
                    module: modules.get(&event.module).cloned().unwrap_or_default(),
                });
            }
        }
        self.roles = auth::role_names(tx).await?;
        let button = self.definition.button.get_or_insert_default();
        let other = text(given, EVENT).filter(|event| *event != button.event);
        if let Some(event) = other {
            // Nothing of what the other one was given means anything.
            button.event = event.to_owned();
            button.values.clear();
        }
        let key = crm_schemas::event_in(&button.event).unwrap_or_default();
        let Some((_, schema)) = crm_schemas::event_with_fields(tx, key).await? else {
            return Ok(());
        };
        self.fields = schema.active_fields().cloned().collect();
        self.asked = crm_schemas::schema_fields(tx, &schema).await?;
        if other.is_some() {
            let required = self.fields.iter().filter(|field| field.required);
            button.values = required
                .map(|field| (field.key.clone(), Sends::Ask))
                .collect();
        }
        if let Ok(record) = catalogue.record(&self.object) {
            let fields: Vec<_> = self.fields.iter().collect();
            self.sources = copies::all(catalogue, record, &fields);
            self.holes = copies::holes(catalogue, record);
        }
        Ok(())
    }

    /// What each setting has now, by the name of its parameter.
    pub fn start(&self) -> Given {
        let mut all = Given::new();
        let mut set = |key: &str, value: Value| {
            all.insert(key.to_owned(), value);
        };
        let Definition {
            guard,
            sort,
            limit,
            places,
            opens,
            adds,
            steps,
            button,
        } = &self.definition;
        match self.component.reading {
            Reading::Button => {
                if let Some(button) = button {
                    self.start_button(button, &mut set);
                }
                return all;
            }
            Reading::Steps => match steps {
                Some(Steps::Choice { information }) => set(SOURCE, json!(information)),
                Some(Steps::Guards { in_order, steps }) => {
                    set(SOURCE, json!(PER_STEP));
                    set(ORDERED, json!(in_order));
                    set(LINES, steps.iter().map(line_of).collect());
                }
                None => {}
            },
            Reading::One | Reading::Many | Reading::Groups | Reading::Times => {
                set(GUARD, json!(guard))
            }
        }
        for place in &self.component.places {
            let key = format!("{PLACES}{}", place.key);
            let plugs = places.get(&place.key).map_or(&[][..], Vec::as_slice);
            if place.most > 1 {
                set(
                    &key,
                    plugs.iter().map(|plug| json!(code_of(plug))).collect(),
                );
                continue;
            }
            set(&key, json!(plugs.first().map(code_of)));
            if let Some(Plug::Text { labels }) = plugs.first() {
                texts_told(&format!("{key}.labels"), labels, &mut set);
            }
        }
        if self.component.reading == Reading::Many {
            set(SORT, json!(sort.as_ref().map(|sort| &sort.information)));
            if let Some(sort) = sort {
                let way = if sort.descending {
                    DESCENDING
                } else {
                    ASCENDING
                };
                set(DIRECTION, json!(way));
            }
            set(LIMIT, json!(limit));
        }
        if self.component.opens {
            set(CLICK, json!(if *opens { OPENING } else { STAYING }));
        }
        if can_add(self.component, &self.object) {
            set(ADDING, json!(adds.is_some()));
            if let Some(adds) = adds {
                texts_told(&format!("{ADDING}.labels"), &adds.labels, &mut set);
            }
        }
        all
    }

    fn start_button(&self, button: &Button, set: &mut impl FnMut(&str, Value)) {
        set(
            EVENT,
            json!(Some(&button.event).filter(|event| !event.is_empty())),
        );
        set(BUTTON_GUARD, json!(button.guard));
        if let Some(otherwise) = &button.otherwise {
            texts_told(OTHERWISE, otherwise, set);
        }
        set(CONFIRM, json!(button.confirm));
        set(QUESTION, json!(texts::spelled(&button.question)));
        for (key, given) in &button.values {
            let key = format!("{SENDS}{key}");
            let mode = match given {
                Sends::Ask => "ask",
                Sends::Constant { value } => {
                    set(&format!("{key}.value"), value.clone());
                    "constant"
                }
                Sends::Copy { source } => {
                    set(&format!("{key}.source"), json!(source));
                    "copy"
                }
                Sends::Text { text } => {
                    set(&format!("{key}.text"), json!(texts::spelled(text)));
                    "text"
                }
            };
            set(&key, json!(mode));
        }
        for role in &self.roles {
            if !role.is_admin {
                let ticked = button.roles.contains(&role.id);
                set(&format!("{ROLE}{}", role.id), json!(ticked));
            }
        }
    }

    /// What is asked for, in the order of the grid. `so_far`: what each has, with what was said
    /// since.
    pub fn parameters(&self, so_far: &Given) -> Vec<Parameter> {
        if self.component.reading == Reading::Button {
            return self.of_button(so_far);
        }
        let mut all = Vec::new();
        if self.component.reading != Reading::Steps {
            all.push(self.guard(GUARD, ONLY_IF, DATA, so_far));
        }
        if self.component.reading == Reading::Many {
            all.extend(self.of_list(so_far));
        }
        for place in &self.component.places {
            all.extend(self.of_place(place, so_far));
        }
        if self.component.opens {
            let choices = [(OPENING, OPENS), (STAYING, NOTHING)];
            let choices = choices.map(|(value, names)| ParameterChoice::new(value, names));
            all.push(
                Parameter::new(CLICK, CLICK_NAMES, WHAT, ParameterKind::Choice)
                    .required()
                    .choices(choices.into()),
            );
        }
        if can_add(self.component, &self.object) {
            all.push(
                Parameter::new(ADDING, ADDS_NAMES, WHAT, ParameterKind::YesNo)
                    .required()
                    .help(ADDS_HELP),
            );
            if is_on(so_far, ADDING) {
                let key = format!("{ADDING}.labels");
                let mut texts = self.texts(&key, ADDS_TEXT, WHAT);
                if let Some(first) = texts.first_mut() {
                    first.help = Some(ADDS_EXAMPLE.into());
                }
                all.extend(texts);
            }
        }
        if self.component.reading == Reading::Steps {
            all.extend(self.of_steps(so_far));
        }
        all
    }

    /// The same words in each language, all in the group of what they are for.
    fn texts(&self, key: &str, names: Names, group: &'static str) -> Vec<Parameter> {
        let all = crm_schemas::asked_texts(key, names, &self.languages);
        let all = all.into_iter().map(|one| Parameter { group, ..one });
        all.collect()
    }

    fn guard(&self, key: &str, names: Names, group: &'static str, so_far: &Given) -> Parameter {
        let now = text(so_far, key);
        Parameter::new(key, names, group, ParameterKind::Choice).choices(self.guard_choices(now))
    }

    /// `now`: one that is there already, whatever became of it.
    fn guard_choices(&self, now: Option<&str>) -> Vec<ParameterChoice> {
        let known = self.guards.iter();
        let mut all: Vec<_> = known
            .map(|(key, labels)| ParameterChoice::new(key, labels.clone()))
            .collect();
        let used = [
            self.definition.guard.as_deref(),
            self.definition
                .button
                .as_ref()
                .and_then(|one| one.guard.as_deref()),
        ];
        // What a program makes up is refused.
        if let Some(now) = now.filter(|now| used.contains(&Some(now)))
            && !all.iter().any(|one| one.value == now)
        {
            all.push(ParameterChoice::new(now, Labels::in_every_language(now)));
        }
        all
    }

    fn of_list(&self, so_far: &Given) -> Vec<Parameter> {
        let chosen = text(so_far, SORT);
        let used = (self.definition.sort.as_ref()).map(|sort| sort.information.as_str());
        let offered = self.offers.iter().filter(|offer| {
            (check::sortable(offer) && !offer.archived) || Some(offer.key.as_str()) == used
        });
        let choices = offered.map(|one| ParameterChoice::new(&one.key, one.labels.clone()));
        let sort = Parameter::new(SORT, SORT_NAMES, DATA, ParameterKind::Choice);
        let sort = sort.choices(choices.collect());
        let mut all = vec![match (chosen, self.usual_order(so_far)) {
            (None, Some(usual)) => sort.help(about(SORT_HELP, "{name}", &usual.labels)),
            _ => sort,
        }];
        if let Some(chosen) = chosen {
            let offer = offer::find(&self.offers, chosen).ok();
            let ways = orders(offer.map_or(Kind::Text, |offer| offer.kind));
            let choices = [ASCENDING, DESCENDING].into_iter().zip(ways);
            let choices = choices.map(|(value, names)| ParameterChoice::new(value, names));
            all.push(
                Parameter::new(DIRECTION, DIRECTION_NAMES, DATA, ParameterKind::Choice)
                    .choices(choices.collect()),
            );
        }
        all.push(Parameter::new(LIMIT, LIMIT_NAMES, DATA, ParameterKind::Number).help(LIMIT_HELP));
        all
    }

    /// What a list follows when nothing is chosen: see `data`.
    fn usual_order(&self, so_far: &Given) -> Option<&Offer> {
        let sorted = self.component.sorted.as_ref();
        let code = sorted.and_then(|one| text(so_far, &format!("{PLACES}{}", one.place)));
        let found = code.and_then(|code| match plug_of(code) {
            Plug::Information { key } => offer::find(&self.offers, &key).ok(),
            _ => None,
        });
        found.or(self.offers.first())
    }

    fn of_place(&self, place: &Place, so_far: &Given) -> Vec<Parameter> {
        let key = format!("{PLACES}{}", place.key);
        let offered = plugs_for(place, &self.offers);
        let now = self.definition.places.get(&place.key).into_iter().flatten();
        // What is there already stays in sight.
        let gone = now.filter(|plug| {
            let code = code_of(plug);
            !offered.iter().any(|one| code_of(one) == code)
        });
        let choices = gone.chain(&offered).map(|plug| {
            let choice = ParameterChoice::new(code_of(plug), name_of(plug, &self.offers));
            match plug {
                Plug::Information { .. } => choice.group(INFORMATION),
                Plug::Calculation { .. } => choice.group(CALCULATIONS),
                Plug::Text { .. } => ParameterChoice {
                    names: WORDS.into(),
                    ..choice
                },
            }
        });
        let choices = choices.collect();
        let several = place.most > 1;
        let kind = match several {
            true => ParameterKind::Choices,
            false => ParameterKind::Choice,
        };
        let one = Parameter::new(&key, place.names.clone(), WHAT, kind).choices(choices);
        let one = Parameter {
            required: place.least > 0,
            ..one
        };
        if several {
            let max = place.most.to_string();
            let help = |language| WHOLE_HELP.get(language).replace("{max}", &max);
            return vec![one.help(Labels::in_each(help))];
        }
        let mut all = vec![one];
        if text(so_far, &key) == Some(WORDS_CODE) {
            all.extend(self.texts(&format!("{key}.labels"), WORDS, WHAT));
        }
        all
    }

    fn of_steps(&self, so_far: &Given) -> Vec<Parameter> {
        let used = match &self.definition.steps {
            Some(Steps::Choice { information }) => Some(information),
            _ => None,
        };
        let lists = self.offers.iter().filter(|offer| {
            let suited = matches!(offer.kind, Kind::Choice | Kind::List) && !offer.several();
            (suited && !offer.archived) || Some(&offer.key) == used
        });
        let lists = lists
            .map(|one| ParameterChoice::new(&one.key, about(VALUES_OF, "{name}", &one.labels)));
        let choices = [ParameterChoice::new(PER_STEP, PER_GUARD)]
            .into_iter()
            .chain(lists);
        let mut all = vec![
            Parameter::new(SOURCE, COME_FROM, STEPS, ParameterKind::Choice)
                .required()
                .choices(choices.collect()),
        ];
        if text(so_far, SOURCE) != Some(PER_STEP) {
            return all;
        }
        let names = crm_schemas::asked_names(&self.languages, false);
        // Neither is required of a step that is known.
        let names = names.into_iter().map(|one| Parameter {
            required: false,
            ..one
        });
        let mut guards = self.guard_choices(None);
        if let Some(Steps::Guards { steps, .. }) = &self.definition.steps {
            for step in steps {
                if !guards.iter().any(|one| one.value == step.guard) {
                    let names = Labels::in_every_language(&step.guard);
                    guards.push(ParameterChoice::new(&step.guard, names));
                }
            }
        }
        let key = Parameter::new("key", KEY_NAMES, STEPS, ParameterKind::Text);
        let guard = Parameter::new("guard", DONE_IF, STEPS, ParameterKind::Choice);
        let columns = [key].into_iter().chain(names);
        let columns = columns.chain([guard.choices(guards)]).collect();
        let (min, max) = (MIN_STEPS.to_string(), MAX_STEPS.to_string());
        let help = |language| {
            let help = LINES_HELP.get(language).replace("{min}", &min);
            help.replace("{max}", &max)
        };
        all.push(
            Parameter::new(LINES, STEPS_NAMES, STEPS, ParameterKind::Lines)
                .columns(columns)
                .help(Labels::in_each(help)),
        );
        all.push(
            Parameter::new(ORDERED, IN_ORDER, STEPS, ParameterKind::YesNo)
                .required()
                .help(IN_ORDER_HELP),
        );
        all
    }

    fn of_button(&self, so_far: &Given) -> Vec<Parameter> {
        let used = self.definition.button.as_ref().map(|one| &one.event);
        let choices = self.events.iter().map(|one| {
            ParameterChoice::new(&one.target, one.labels.clone()).group(one.module.clone())
        });
        let mut choices: Vec<_> = choices.collect();
        // One that it sends already stays in sight, out of reach or not.
        if let Some(used) = used.filter(|used| !used.is_empty() && !self.fields.is_empty())
            && !choices.iter().any(|one| one.value == **used)
        {
            choices.push(ParameterChoice::new(used, Labels::in_every_language(used)));
        }
        let event = Parameter::new(EVENT, EVENT_NAMES, BUTTON, ParameterKind::Choice).required();
        let event = match choices.is_empty() {
            true => event.help(NO_EVENT),
            false => event.choices(choices),
        };
        let mut all = vec![event, self.guard(BUTTON_GUARD, ONLY_IF, BUTTON, so_far)];
        if text(so_far, BUTTON_GUARD).is_some() {
            let mut texts = self.texts(OTHERWISE, OTHERWISE_NAMES, BUTTON);
            if let Some(first) = texts.first_mut() {
                first.help = Some(OTHERWISE_HELP.into());
            }
            all.extend(texts);
        }
        for field in &self.fields {
            all.extend(self.of_field(field, so_far));
        }
        all.push(
            Parameter::new(CONFIRM, CONFIRM_NAMES, BUTTON, ParameterKind::YesNo).help(CONFIRM_HELP),
        );
        if is_on(so_far, CONFIRM) {
            let question =
                Parameter::new(QUESTION, QUESTION_NAMES, BUTTON, ParameterKind::LongText);
            all.push(question.help(self.holes_help()));
        }
        let roles = self.roles.iter().filter(|role| !role.is_admin);
        all.extend(roles.map(|role| {
            let key = format!("{ROLE}{}", role.id);
            Parameter::new(key, role.labels(), ROLES, ParameterKind::Check)
        }));
        all
    }

    /// Where the value of a field of the event comes from, then what it is.
    fn of_field(&self, field: &Field, so_far: &Given) -> Vec<Parameter> {
        let key = format!("{SENDS}{}", field.key);
        let sources = self.sources.iter();
        let sources: Vec<_> = sources
            .filter(|one| one.suits.contains(&field.key))
            .collect();
        // Another environment may not have the same records: a link is never set for good.
        let fixed = !matches!(
            field.field_type,
            FieldType::Link | FieldType::File | FieldType::Object
        );
        let composed = field.field_type == FieldType::Text && !field.multiple;
        let modes = [
            ("ask", ASKED, true),
            ("constant", CONSTANT, fixed),
            ("copy", COPIED, !sources.is_empty()),
            ("text", COMPOSED, composed),
        ];
        let modes = modes.into_iter().filter(|(_, _, possible)| *possible);
        let modes = modes.map(|(value, names, _)| ParameterChoice::new(value, names));
        let mode = Parameter::new(&key, field.labels.clone(), VALUES, ParameterKind::Choice);
        let mut all = vec![Parameter {
            required: field.required,
            ..mode.choices(modes.collect())
        }];
        let labels = || field.labels.clone();
        match text(so_far, &key) {
            Some("copy") => {
                let choices = sources.iter().map(|one| {
                    ParameterChoice::new(&one.key, one.labels.clone()).group(one.from.clone())
                });
                let source = format!("{key}.source");
                all.push(
                    Parameter::new(source, labels(), VALUES, ParameterKind::Choice)
                        .required()
                        .choices(choices.collect()),
                );
            }
            Some("text") => all.push(
                Parameter::new(
                    format!("{key}.text"),
                    labels(),
                    VALUES,
                    ParameterKind::LongText,
                )
                .required()
                .help(self.holes_help()),
            ),
            _ => {}
        }
        all
    }

    /// What can be written between braces: all that the record says, and the way to what it
    /// leads to.
    fn holes_help(&self) -> Labels {
        Labels::in_each(|language| {
            let mut seen = Vec::new();
            let told = self.holes.iter().filter_map(|one| {
                let name = said(&one.labels, language);
                let link = one.key.split('.').nth(1).unwrap_or_default();
                let is_own = matches!(link, "fields" | "extended");
                if is_own {
                    return Some(format!("{{{}}} ({name})", one.key));
                }
                // One is enough to tell how the others are written.
                let first = !seen.contains(&link);
                seen.push(link);
                let from = said(&one.from, language);
                first.then(|| format!("{{{}}} ({from} · {name})", one.key))
            });
            let told: Vec<_> = told.collect();
            format!("{} {}", HOLES_HELP.get(language), told.join(", "))
        })
    }

    /// The fixed values of a button: each is asked for as its field is.
    pub fn fields(&self, so_far: &Given) -> Vec<fields::Field> {
        let fixed = self.asked.iter().filter(|field| {
            let mode = text(so_far, &format!("{SENDS}{}", field.key));
            mode == Some("constant")
        });
        let fixed = fixed.map(|field| fields::Field {
            key: format!("{SENDS}{}.value", field.key),
            required: true,
            ..field.clone()
        });
        fixed.collect()
    }

    /// What was given, back as settings. `values`: every one of them, as [`Setting::start`]
    /// tells them.
    pub fn read(&self, values: &Given) -> Readable<Read> {
        let languages = &Language::ALL;
        let mut read = Read::default();
        let definition = &mut read.definition;
        if self.component.reading == Reading::Button {
            definition.button = Some(self.read_button(values)?);
            return Ok(read);
        }
        if self.component.reading != Reading::Steps {
            definition.guard = text(values, GUARD).map(str::to_owned);
        }
        for place in &self.component.places {
            let key = format!("{PLACES}{}", place.key);
            let codes: Vec<&str> = match values.get(&key) {
                Some(Value::Array(codes)) => codes.iter().filter_map(Value::as_str).collect(),
                Some(Value::String(code)) if !code.is_empty() => vec![code],
                _ => continue,
            };
            let plugs = codes.into_iter().map(|code| match plug_of(code) {
                Plug::Text { .. } => Plug::Text {
                    labels: crm_schemas::given_texts(values, &format!("{key}.labels"), languages),
                },
                plug => plug,
            });
            definition.places.insert(place.key.clone(), plugs.collect());
        }
        if self.component.reading == Reading::Many {
            definition.sort = text(values, SORT).map(|information| Sort {
                information: information.to_owned(),
                descending: text(values, DIRECTION) == Some(DESCENDING),
            });
            let limit = values.get(LIMIT).and_then(Value::as_f64);
            // What is no such number is refused with the others that are out of range.
            definition.limit = limit.map(|limit| {
                let whole = limit.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&limit);
                if whole {
                    format!("{limit:.0}").parse().unwrap_or(0)
                } else {
                    0
                }
            });
        }
        definition.opens = self.component.opens && text(values, CLICK) == Some(OPENING);
        if can_add(self.component, &self.object) && is_on(values, ADDING) {
            let labels = crm_schemas::given_texts(values, &format!("{ADDING}.labels"), languages);
            definition.adds = Some(Adds { labels });
        }
        if self.component.reading == Reading::Steps {
            match text(values, SOURCE) {
                Some(PER_STEP) => {
                    let (steps, lines) = self.read_steps(values)?;
                    read.definition.steps = Some(Steps::Guards {
                        in_order: values.get(ORDERED) != Some(&json!(false)),
                        steps,
                    });
                    read.lines = lines;
                }
                Some(information) => {
                    let information = information.to_owned();
                    definition.steps = Some(Steps::Choice { information });
                }
                None => {}
            }
        }
        Ok(read)
    }

    /// With the line of each one, for those that were given.
    fn read_steps(&self, values: &Given) -> Readable<(Vec<Step>, Vec<Option<usize>>)> {
        let now: &[Step] = match &self.definition.steps {
            Some(Steps::Guards { steps, .. }) => steps,
            _ => &[],
        };
        let lines = values.get(LINES).and_then(Value::as_array);
        let lines: Vec<_> = lines
            .into_iter()
            .flatten()
            .filter_map(Value::as_object)
            .collect();
        let mut keys: Vec<String> = now.iter().map(|step| step.key.clone()).collect();
        let before = keys.clone();
        let mut given: Vec<Step> = Vec::with_capacity(lines.len());
        for (at, line) in lines.iter().enumerate() {
            let on = |error: crm_kernel::Error, name: &str| {
                let field = format!("{LINES}[{at}].{name}");
                Box::new(Refused { field, error })
            };
            let step = match text(line, "key").map(str::trim) {
                Some(key) => {
                    let known = now.iter().find(|step| step.key == key);
                    let reason = || crate::Reason::UnknownStep {
                        key: key.to_owned(),
                    };
                    let twice = given.iter().any(|step| step.key == key);
                    if twice {
                        let key = key.to_owned();
                        let error = crate::Reason::ElementTwice { key };
                        return Err(on(crm_kernel::Error::invalid(error), "key"));
                    }
                    let known =
                        known.ok_or_else(|| on(crm_kernel::Error::invalid(reason()), "key"));
                    known?.clone()
                }
                None => {
                    let mut n = keys.len() + 1;
                    while keys.contains(&format!("step_{n}")) {
                        n += 1;
                    }
                    let key = format!("step_{n}");
                    keys.push(key.clone());
                    Step {
                        key,
                        labels: Labels::default(),
                        guard: String::new(),
                    }
                }
            };
            let labels = Language::ALL.into_iter().filter_map(|language| {
                let name = match line.get(&format!("labels.{}", language.code())) {
                    Some(given) => given.as_str(),
                    None => step.labels.get(language),
                };
                Some((language, name.filter(|name| !name.is_empty())?.to_owned()))
            });
            let labels = labels.collect();
            let guard = match line.get("guard") {
                Some(given) => given.as_str().unwrap_or_default().to_owned(),
                None => step.guard.clone(),
            };
            if guard.is_empty() {
                let required = crm_kernel::Error::invalid(crm_kernel::Reason::Required);
                return Err(on(required, "guard"));
            }
            given.push(Step {
                labels,
                guard,
                ..step
            });
        }
        let order: Vec<String> = given.iter().map(|step| step.key.clone()).collect();
        let order = crm_schemas::in_given_order(&before, &order);
        let all = order.iter().filter_map(|key| {
            let at = given.iter().position(|step| step.key == *key);
            let step = at.map(|at| &given[at]);
            let step = step.or_else(|| now.iter().find(|step| step.key == *key))?;
            Some((step.clone(), at))
        });
        Ok(all.unzip())
    }

    fn read_button(&self, values: &Given) -> Readable<Button> {
        let composed = |key: &str| {
            let text = text(values, key).unwrap_or_default();
            texts::read(text).map_err(|error| {
                let field = key.to_owned();
                Box::new(Refused { field, error })
            })
        };
        let mut sends = std::collections::BTreeMap::new();
        for field in &self.fields {
            let key = format!("{SENDS}{}", field.key);
            let given = match text(values, &key) {
                Some("constant") => {
                    let value = values.get(&format!("{key}.value"));
                    let value = value.cloned().unwrap_or_default();
                    Sends::Constant { value }
                }
                Some("copy") => {
                    let source = text(values, &format!("{key}.source"));
                    let source = source.unwrap_or_default().to_owned();
                    Sends::Copy { source }
                }
                Some("text") => Sends::Text {
                    text: composed(&format!("{key}.text"))?,
                },
                Some(_) => Sends::Ask,
                None => continue,
            };
            sends.insert(field.key.clone(), given);
        }
        let guard = text(values, BUTTON_GUARD).map(str::to_owned);
        let otherwise = crm_schemas::given_texts(values, OTHERWISE, &Language::ALL);
        let confirm = is_on(values, CONFIRM);
        let now = self.definition.button.as_ref();
        // One that is not known here stays until someone unticks it on the screen.
        let unknown = now.into_iter().flat_map(|now| &now.roles);
        let unknown = unknown.filter(|id| !self.roles.iter().any(|role| role.id == **id));
        let ticked = values.iter().filter(|(_, value)| **value == json!(true));
        let ticked = ticked.filter_map(|(key, _)| key.strip_prefix(ROLE)?.parse().ok());
        let roles: Vec<Uuid> = ticked.chain(unknown.copied()).collect();
        Ok(Button {
            event: text(values, EVENT).unwrap_or_default().to_owned(),
            values: sends,
            otherwise: guard.as_ref().map(|_| otherwise),
            guard,
            confirm,
            question: match confirm {
                true => composed(QUESTION)?,
                false => Vec::new(),
            },
            roles,
        })
    }

    /// What became of what is given whole, and of the steps.
    pub fn parts(&self, before: &Definition, after: &Definition) -> Option<Parts> {
        let mut parts = Parts::default();
        let several = self.component.places.iter().filter(|place| place.most > 1);
        let mut told = false;
        for place in several {
            told = true;
            let codes = |of: &Definition| -> Vec<String> {
                let plugs = of.places.get(&place.key).into_iter().flatten();
                plugs.map(code_of).collect()
            };
            let (was, now) = (codes(before), codes(after));
            for code in &now {
                match was.contains(code) {
                    true => parts.kept.push(code.clone()),
                    false => parts.added.push(code.clone()),
                }
            }
            parts
                .removed
                .extend(was.into_iter().filter(|code| !now.contains(code)));
        }
        if let Some(Steps::Guards { steps, .. }) = &after.steps {
            told = true;
            let was: &[Step] = match &before.steps {
                Some(Steps::Guards { steps, .. }) => steps,
                _ => &[],
            };
            for step in steps {
                let among = match was.iter().find(|one| one.key == step.key) {
                    None => &mut parts.added,
                    Some(one) if one == step => &mut parts.kept,
                    Some(_) => &mut parts.changed,
                };
                among.push(step.key.clone());
            }
        }
        told.then_some(parts)
    }

    /// The parameter that a refusal of the settings is about.
    pub fn told_at(&self, path: &str, read: &Read) -> String {
        let lines = &read.lines;
        if let Some(rest) = path.strip_prefix(LINES).filter(|rest| !rest.is_empty()) {
            let (at, rest) = rest
                .trim_start_matches('[')
                .split_once(']')
                .unwrap_or_default();
            let line = at.parse().ok().and_then(|at: usize| *lines.get(at)?);
            return match line {
                Some(line) => format!("{LINES}[{line}]{rest}"),
                None => LINES.to_owned(),
            };
        }
        if let Some(rest) = path.strip_prefix(PLACES) {
            let (place, rest) = rest.split_once('[').unwrap_or((rest, ""));
            let (at, rest) = rest.split_once(']').unwrap_or_default();
            let mut places = self.component.places.iter();
            let several = places.any(|one| one.key == place && one.most > 1);
            return match rest.starts_with(".labels.") {
                _ if at.is_empty() => format!("{PLACES}{place}"),
                true => format!("{PLACES}{place}{rest}"),
                false if several => format!("{PLACES}{place}[{at}]"),
                false => format!("{PLACES}{place}"),
            };
        }
        if let Some(rest) = path.strip_prefix(SENDS) {
            let (key, rest) = rest.split_once('.').unwrap_or((rest, ""));
            let given = read.button_value(key);
            return match (rest.is_empty(), given) {
                (false, _) => format!("{SENDS}{key}.text"),
                (true, Some(Sends::Constant { .. })) => format!("{SENDS}{key}.value"),
                (true, _) => format!("{SENDS}{key}"),
            };
        }
        match path {
            "definition.steps.information" => SOURCE.to_owned(),
            "definition.sort.information" => SORT.to_owned(),
            path if path.starts_with(QUESTION) => QUESTION.to_owned(),
            // Where it is, it means nothing any more with this form.
            path if path.starts_with("sections") => "component".to_owned(),
            path => path.to_owned(),
        }
    }
}

/// Settings that were read, with the line that each step was given in.
#[derive(Default)]
pub struct Read {
    pub definition: Definition,
    pub lines: Vec<Option<usize>>,
}

impl Read {
    fn button_value(&self, key: &str) -> Option<&Sends> {
        self.definition.button.as_ref()?.values.get(key)
    }
}

type Readable<T> = std::result::Result<T, Box<Refused>>;

/// What cannot even be read.
pub struct Refused {
    pub field: String,
    pub error: crm_kernel::Error,
}

fn texts_told(key: &str, labels: &Labels, set: &mut impl FnMut(&str, Value)) {
    for (language, text) in labels.iter() {
        set(&format!("{key}.{}", language.code()), json!(text));
    }
}

/// A step as a program gives it back.
fn line_of(step: &Step) -> Value {
    let mut line: Given = crm_schemas::labels_told(&step.labels).collect();
    line.insert("key".to_owned(), json!(step.key));
    line.insert("guard".to_owned(), json!(step.guard));
    Value::Object(line)
}

/// Both directions, in words.
fn orders(kind: Kind) -> [Names; 2] {
    match kind {
        Kind::Number | Kind::Duration => NUMBER_ORDERS,
        Kind::Date => DATE_ORDERS,
        Kind::Boolean => BOOLEAN_ORDERS,
        Kind::Choice | Kind::List => LISTED_ORDERS,
        _ => TEXT_ORDERS,
    }
}

/// Those of these parameters, in the order of the grid.
pub fn groups(parameters: &[Parameter]) -> Vec<ParameterGroup> {
    let ours = [
        (DATA, DATA_NAMES, None),
        (WHAT, WHAT_NAMES, None),
        (STEPS, STEPS_NAMES, None),
        (BUTTON, DOES_NAMES, None),
        (VALUES, VALUES_NAMES, Some(VALUES_HELP)),
        (ROLES, ROLES_NAMES, Some(ROLES_HELP)),
    ];
    let ours = ours.map(|(key, names, help)| ParameterGroup { key, names, help });
    let used = |group: &ParameterGroup| parameters.iter().any(|one| one.group == group.key);
    let mut all = crm_schemas::asked_groups(parameters);
    all.extend(ours.into_iter().filter(used));
    all
}
