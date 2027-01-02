//! The widgets of « Modules », as a program makes, opens, sets and deletes them. What is asked
//! of each is in `widget_settings`, and the screen has its grid from there too.

use crm_guards::Catalogue;
use crm_kernel::building::{Built, Form, Site, Wrong};
use crm_kernel::culture::{self, Labels, Language, Names};
use crm_kernel::deeds::Deed;
use crm_kernel::elements::{Detail, Element, Section as Part};
use crm_kernel::parameters::{Parameter, ParameterChoice, ParameterKind};
use crm_kernel::screens::ScreenType;
use crm_kernel::views::{Column, Kind as Told, Line, Lines, Table};
use crm_kernel::{Error, Result, TenantTx, conditions, uses};
use crm_schemas::{ActionForm, BASE, GENERAL, ModuleAction, ToldAction, block_of};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::check::{self, MIN_STEPS};
use crate::component::{Component, Reading};
use crate::model::{Definition, Steps, Widget, WidgetInput};
use crate::offer::{self, Offer};
use crate::widget_settings::{self as settings, Given, Setting, needs_one, said, text};
use crate::widget_words::*;
use crate::{Reason, WIDGETS, button::Button, layout, reach, store};

pub const ADD: &str = "add_widget";
const UPDATE: &str = "update";
const DELETE: &str = "delete";
const REMOVE_STEP: &str = "remove_step";

const KEY: &str = "key";
const COMPONENT: &str = "component";
const OBJECT: &str = "object";
const STEP: &str = "step";
const CONFIRMED: &str = "confirmed";

/// Nothing for what is not one, nor for one that is archived with its module.
async fn own_widget(tx: &mut TenantTx, element: &Element) -> Result<Option<Widget>> {
    if element.table != Some(WIDGETS) || element.archived_at.is_some() {
        return Ok(None);
    }
    store::get(tx, element.id).await.map(Some)
}

fn steps_of(definition: &Definition) -> &[crate::model::Step] {
    match &definition.steps {
        Some(Steps::Guards { steps, .. }) => steps,
        _ => &[],
    }
}

pub async fn deeds(tx: &mut TenantTx, site: &Site) -> Result<Vec<Deed>> {
    match site {
        Site::Modules => Ok(Vec::new()),
        Site::Module { id, key } => {
            let modules = crm_schemas::every_module(tx).await?;
            let mut modules = modules.iter();
            let is_open = modules.any(|one| one.id == *id && one.archived_at.is_none());
            if !is_open && key != BASE {
                return Ok(Vec::new());
            }
            let lock = crm_schemas::lock_of(tx, key).await?;
            Ok(vec![crm_schemas::module_deed(
                ModuleAction::AddWidget.told(lock.as_ref()),
            )])
        }
        Site::Element(element) => {
            let Some(widget) = own_widget(tx, element).await? else {
                return Ok(Vec::new());
            };
            let [update, delete] = actions(tx, &widget).await?;
            let mut all = vec![crm_schemas::module_deed(update)];
            if !steps_of(&widget.definition).is_empty() {
                let lock = crm_schemas::lock_of(tx, block_of(&widget.object)).await?;
                all.push(Deed {
                    is_allowed: all[0].is_allowed,
                    off: lock,
                    ..Deed::new(REMOVE_STEP, REMOVES_STEP, None)
                });
            }
            all.push(crm_schemas::module_deed(delete));
            Ok(all)
        }
    }
}

/// To set it, then to delete it.
async fn actions(tx: &mut TenantTx, widget: &Widget) -> Result<[ToldAction; 2]> {
    let lock = crm_schemas::lock_of(tx, block_of(&widget.object)).await?;
    let pages = Pages::of(tx, &widget.key).await?;
    Ok(told(lock.as_ref(), &pages.names()))
}

/// The same. `lock`: why nothing of its module can be changed. `pages`: those that have it.
pub fn told(lock: Option<&Error>, pages: &[Labels]) -> [ToldAction; 2] {
    let placed = (!pages.is_empty()).then(|| {
        let otherwise = on_these(SHOWN_ON, pages, pages.len());
        Error::conflict(Reason::WidgetPlaced { otherwise })
    });
    [
        ModuleAction::Update.told(lock),
        ToldAction::new(ModuleAction::Delete, DELETES, lock.or(placed.as_ref())),
    ]
}

/// A sentence about pages.
fn on_these(sentence: Names, pages: &[Labels], count: usize) -> Labels {
    Labels::in_each(|language| {
        let all: Vec<_> = pages.iter().map(|one| said(one, language)).collect();
        let told = sentence.get(language).replace("{pages}", &all.join(", "));
        told.replace("{count}", &count.to_string())
    })
}

/// Where a widget is.
struct Pages {
    /// Those that the person sees.
    seen: Vec<Labels>,
    hidden: usize,
}

impl Pages {
    async fn of(tx: &mut TenantTx, widget: &str) -> Result<Self> {
        let layouts = layout::all(tx).await?;
        let screens = tx.screens().await?;
        let records = tx.records().await?;
        let ctx = tx.context().clone();
        let sees = |screen: &&ScreenType| {
            let of = |object| records.iter().find(|one| one.object.name == object);
            let record = screen.screen.object.and_then(of);
            screen.page.is_none_or(|page| ctx.allows(page.read))
                && record.is_none_or(|record| ctx.allows(record.table.read))
        };
        let known: Vec<_> = screens.iter().filter(sees).cloned().collect();
        let all = layout::with_widget(&layouts, &screens, widget).len();
        let seen = layout::with_widget(&layouts, &known, widget);
        Ok(Self {
            hidden: all - seen.len(),
            seen: seen.into_iter().map(|page| page.labels).collect(),
        })
    }

    fn count(&self) -> usize {
        self.seen.len() + self.hidden
    }

    /// Those that nobody names, only counted.
    fn hidden(&self) -> Option<Labels> {
        let [one, several] = HIDDEN_PAGES;
        let names = if self.hidden > 1 { several } else { one };
        let count = self.hidden.to_string();
        let told = |language| names.get(language).replace("{count}", &count);
        (self.hidden > 0).then(|| Labels::in_each(told))
    }

    /// The hidden ones last, all together.
    fn names(&self) -> Vec<Labels> {
        self.seen.iter().cloned().chain(self.hidden()).collect()
    }

    fn told(&self, sentence: Names) -> Labels {
        on_these(sentence, &self.names(), self.count())
    }
}

/// Some sentences, one after the other.
pub fn together(all: &[Labels]) -> Labels {
    Labels::in_each(|language| {
        let all: Vec<_> = all.iter().map(|one| said(one, language)).collect();
        all.join(" ")
    })
}

/// What the person has to agree with, when there is something.
pub fn confirmed(consequences: &[Labels]) -> Option<Parameter> {
    (!consequences.is_empty()).then(|| {
        Parameter::new(CONFIRMED, CONFIRMED_NAMES, GENERAL, ParameterKind::YesNo)
            .required()
            .help(together(consequences))
    })
}

/// Refuses as long as the person has not agreed.
pub fn check_confirmed(consequences: &[Labels], values: &Given) -> Option<Built> {
    let agreed = consequences.is_empty() || values.get(CONFIRMED) == Some(&json!(true));
    (!agreed).then(|| {
        Built::Wrong(vec![Wrong {
            field: CONFIRMED.to_owned(),
            error: Error::invalid(Reason::ConfirmationNeeded),
        }])
    })
}

/// A widget that exists, as someone is changing it.
struct Draft<'a> {
    setting: Setting<'a>,
    consequences: Vec<Labels>,
    is_placed: bool,
}

async fn offers_of(tx: &mut TenantTx, object: &str) -> Result<Vec<Offer>> {
    let catalogue = Catalogue::load(tx).await?;
    Ok(offer::of(&catalogue, object))
}

impl<'a> Draft<'a> {
    async fn of(
        tx: &mut TenantTx,
        components: &'a [Component],
        widget: &Widget,
        given: &Given,
    ) -> Result<Self> {
        let former = check::find(components, &widget.component)?;
        let chosen = text(given, COMPONENT);
        let chosen = chosen.and_then(|key| check::find(components, key).ok());
        let component = chosen.unwrap_or(former);
        let pages = Pages::of(tx, &widget.key).await?;
        let is_placed = pages.count() > 0;
        // Of one that is placed, it is refused.
        let object = text(given, OBJECT).filter(|_| !is_placed);
        let object = match object {
            Some(object) if in_module(tx, block_of(&widget.object)).await?.has(object) => object,
            _ => &widget.object,
        };
        let now = &widget.definition.0;
        let mut definition = now.clone();
        let mut consequences = Vec::new();
        if pages.count() > 1 {
            consequences.push(pages.told(ALL_CHANGE));
        }
        if object != widget.object || component.key != former.key {
            let offers = offers_of(tx, &widget.object).await?;
            if object != widget.object {
                definition = settings::emptied(&definition);
            }
            if component.key != former.key {
                definition = settings::reshaped(&definition, component, object, &offers);
            }
            let guards = conditions::about(tx, &widget.object).await?;
            let lost = settings::lost((former, now, &offers), &definition, &guards);
            if !lost.is_empty() {
                consequences.push(Labels::in_each(|language| {
                    let all: Vec<_> = lost.iter().map(|one| said(one, language)).collect();
                    LOST.get(language).replace("{lost}", &all.join(", "))
                }));
            }
        }
        let setting = Setting::load(tx, (component, object.to_owned()), definition, given).await?;
        Ok(Self {
            setting,
            consequences,
            is_placed,
        })
    }
}

/// The objects of a module that the person can show in a widget.
struct Objects(Vec<Shown>);

struct Shown {
    object: &'static str,
    one: Names,
    several: Names,
}

impl Objects {
    fn has(&self, object: &str) -> bool {
        self.find(object).is_some()
    }

    fn find(&self, object: &str) -> Option<&Shown> {
        self.0.iter().find(|one| one.object == object)
    }
}

async fn in_module(tx: &mut TenantTx, module: &str) -> Result<Objects> {
    let catalogue = Catalogue::load(tx).await?;
    let ctx = tx.context();
    let records = catalogue.records();
    let records = records
        .iter()
        .filter(|one| block_of(one.object.name) == module);
    let records = records.filter(|one| ctx.allows(crm_guards::read(one)));
    let shown = records.map(|one| Shown {
        object: one.object.name,
        one: one.object.names,
        several: one.table.names,
    });
    Ok(Objects(shown.collect()))
}

/// Those that a widget of this module can have. `now`: the one that it has.
async fn component_choices(
    tx: &mut TenantTx,
    components: &[Component],
    object: Option<&str>,
    now: Option<&str>,
) -> Result<Vec<ParameterChoice>> {
    let modules = crm_schemas::module_names(tx).await?;
    let mut all = Vec::new();
    for component in components {
        let known = now == Some(component.key.as_str());
        let allowed = match object {
            Some(object) => known || reach::allows(tx, object, &component.key, None).await?,
            None => component.form.is_none(),
        };
        if !allowed {
            continue;
        }
        let choice = ParameterChoice::new(&component.key, component.names.clone());
        all.push(match &component.form {
            None => choice,
            Some(form) => {
                let module = modules.get(&form.module).cloned();
                let module = module.unwrap_or_else(|| Labels::in_every_language(&form.module));
                choice.group(module).help(FORM_HELP)
            }
        });
    }
    Ok(all)
}

fn component_asked(choices: Vec<ParameterChoice>) -> Parameter {
    Parameter::new(COMPONENT, FORM_NAMES, settings::DATA, ParameterKind::Choice)
        .required()
        .choices(choices)
}

fn object_asked(objects: &Objects) -> Parameter {
    let choices = objects.0.iter();
    let choices = choices.map(|one| ParameterChoice::new(one.object, one.one));
    Parameter::new(OBJECT, OBJECT_NAMES, settings::DATA, ParameterKind::Choice)
        .required()
        .choices(choices.collect())
}

/// One that does not exist yet: its form, its object, then what it shows.
struct New<'a> {
    objects: Objects,
    component: Option<&'a Component>,
    setting: Option<Setting<'a>>,
}

impl<'a> New<'a> {
    async fn of(
        tx: &mut TenantTx,
        components: &'a [Component],
        module: &str,
        given: &Given,
    ) -> Result<Self> {
        let objects = in_module(tx, module).await?;
        let component = text(given, COMPONENT);
        let component = component.and_then(|key| check::find(components, key).ok());
        let object = match (text(given, OBJECT), objects.0.as_slice()) {
            (Some(object), _) => objects.find(object),
            (None, [only]) => Some(only),
            (None, _) => None,
        };
        let setting = match (component, object) {
            (Some(component), Some(shown)) => {
                let object = shown.object.to_owned();
                let definition = blank(component);
                Some(Setting::load(tx, (component, object), definition, given).await?)
            }
            _ => None,
        };
        Ok(Self {
            objects,
            component,
            setting,
        })
    }

    /// As its object is called, but for a button.
    fn names(&self) -> Option<Names> {
        let setting = self.setting.as_ref()?;
        let shown = self.objects.find(&setting.object)?;
        match self.component?.reading {
            Reading::Button => None,
            _ if needs_one(self.component?) => Some(shown.one),
            _ => Some(shown.several),
        }
    }
}

fn blank(component: &Component) -> Definition {
    Definition {
        opens: component.opens,
        steps: (component.reading == Reading::Steps).then(|| Steps::Guards {
            in_order: true,
            steps: Vec::new(),
        }),
        button: (component.reading == Reading::Button).then(Button::default),
        ..Definition::default()
    }
}

/// What was said so far, over what it has.
fn so_far(start: &Given, given: &Given) -> Given {
    let mut all = start.clone();
    all.extend(given.clone());
    all
}

/// Nothing is not the same as being empty: what is required has to be given.
fn filled(start: Given) -> Given {
    start
        .into_iter()
        .filter(|(_, one)| !one.is_null())
        .collect()
}

pub async fn form(
    tx: &mut TenantTx,
    components: &[Component],
    site: &Site,
    (key, given): (&str, &Given),
) -> Result<Option<Form>> {
    match (key, site) {
        (ADD, Site::Module { key: module, .. }) => {
            let new = New::of(tx, components, module, given).await?;
            let languages = culture::languages(tx).await?;
            let mut parameters = crm_schemas::asked_names(&languages, true);
            parameters.push(crm_schemas::asked_key(true));
            let any = new.objects.0.first().map(|one| one.object);
            let choices = component_choices(tx, components, any, None).await?;
            parameters.push(component_asked(choices));
            parameters.push(object_asked(&new.objects));
            let mut start = Given::new();
            if let Some(names) = new.names() {
                let mut asked = languages.clone();
                asked.push(Language::En);
                let names = asked
                    .into_iter()
                    .map(|one| (one, names.get(one).to_owned()));
                start.extend(crm_schemas::labels_told(&names.collect()));
            }
            if let Some(setting) = &new.setting {
                start.insert(OBJECT.to_owned(), json!(setting.object));
                start.extend(setting.start());
            }
            if let Some(english) = text(&so_far(&start, given), "labels.en") {
                let key = new_key(tx, english).await?;
                start.insert(KEY.to_owned(), json!(key));
            }
            let now = so_far(&start, given);
            let fields = new.setting.as_ref().map(|one| one.fields(&now));
            if let Some(setting) = &new.setting {
                parameters.extend(setting.parameters(&now));
            }
            Ok(Some(Form {
                groups: settings::groups(&parameters),
                fields: fields.unwrap_or_default(),
                parameters,
                start: filled(start),
                ..Form::default()
            }))
        }
        (UPDATE, Site::Element(element)) => {
            let Some(widget) = own_widget(tx, element).await? else {
                return Ok(None);
            };
            let draft = Draft::of(tx, components, &widget, given).await?;
            let mut start = draft.setting.start();
            start.extend(crm_schemas::labels_told(&widget.labels));
            start.insert(KEY.to_owned(), json!(widget.key));
            start.insert(COMPONENT.to_owned(), json!(widget.component));
            start.insert(OBJECT.to_owned(), json!(widget.object));
            let now = so_far(&start, given);
            let fields = draft.setting.fields(&now);
            let mut parameters = for_widget(tx, components, &widget, &draft).await?;
            parameters.extend(draft.setting.parameters(&now));
            parameters.extend(confirmed(&draft.consequences));
            Ok(Some(Form {
                groups: settings::groups(&parameters),
                fields,
                parameters,
                start: filled(start),
                version: Some(widget.version),
                ..Form::default()
            }))
        }
        (REMOVE_STEP, Site::Element(element)) => {
            let Some(widget) = own_widget(tx, element).await? else {
                return Ok(None);
            };
            let steps = steps_of(&widget.definition).iter();
            let steps = steps.map(|one| ParameterChoice::new(&one.key, one.labels.clone()));
            let step = Parameter::new(STEP, STEP_NAMES, GENERAL, ParameterKind::Choice);
            let mut parameters = vec![step.required().choices(steps.collect())];
            parameters.extend(confirmed(&on_pages(tx, &widget).await?));
            Ok(Some(Form {
                groups: settings::groups(&parameters),
                parameters,
                version: Some(widget.version),
                ..Form::default()
            }))
        }
        (DELETE, Site::Element(element)) => {
            let Some(widget) = own_widget(tx, element).await? else {
                return Ok(None);
            };
            let pages = Pages::of(tx, &widget.key).await?;
            let parameters: Vec<_> = confirmed(&going(&pages)).into_iter().collect();
            Ok(Some(Form {
                groups: settings::groups(&parameters),
                parameters,
                ..Form::default()
            }))
        }
        _ => Ok(None),
    }
}

/// What the grid of a widget starts with, whatever its form.
async fn for_widget(
    tx: &mut TenantTx,
    components: &[Component],
    widget: &Widget,
    draft: &Draft<'_>,
) -> Result<Vec<Parameter>> {
    let languages = culture::languages(tx).await?;
    let mut all = crm_schemas::asked_names(&languages, false);
    all.push(crm_schemas::asked_key(false));
    let now = Some(widget.component.as_str());
    let choices = component_choices(tx, components, Some(&widget.object), now).await?;
    all.push(component_asked(choices));
    let kept = Error::conflict(Reason::ObjectKept);
    let objects = in_module(tx, block_of(&widget.object)).await?;
    all.push(object_asked(&objects).off(draft.is_placed.then_some(&kept)));
    Ok(all)
}

/// The grid of the screen, for a widget as it is being set there. `id`: none for a new one.
pub async fn screen_form(
    tx: &mut TenantTx,
    components: &[Component],
    id: Option<Uuid>,
    draft: WidgetInput,
) -> Result<ActionForm> {
    let component = check::find(components, &draft.component)?;
    let module = block_of(&draft.object).to_owned();
    let languages = culture::languages(tx).await?;
    let mut parameters = crm_schemas::asked_names(&languages, id.is_none());
    parameters.push(crm_schemas::asked_key(id.is_none()));
    let (action, is_placed) = match id {
        None => {
            let lock = crm_schemas::lock_of(tx, &module).await?;
            (ModuleAction::AddWidget.told(lock.as_ref()), false)
        }
        Some(id) => {
            let widget = store::get(tx, id).await?;
            let [update, _] = actions(tx, &widget).await?;
            (update, Pages::of(tx, &widget.key).await?.count() > 0)
        }
    };
    let (object, now) = (Some(draft.object.as_str()), Some(draft.component.as_str()));
    let choices = component_choices(tx, components, object, now).await?;
    parameters.push(component_asked(choices));
    let kept = Error::conflict(Reason::ObjectKept);
    let objects = in_module(tx, &module).await?;
    parameters.push(object_asked(&objects).off(is_placed.then_some(&kept)));
    let chosen = (component, draft.object);
    let setting = Setting::load(tx, chosen, draft.definition, &Given::new()).await?;
    parameters.extend(setting.parameters(&setting.start()));
    // Each step has its own inputs there.
    parameters.retain(|one| one.key != settings::LINES);
    let groups = settings::groups(&parameters);
    Ok(ActionForm::with(action, groups, parameters))
}

/// What a widget that is on several pages changes, whatever is done to it.
async fn on_pages(tx: &mut TenantTx, widget: &Widget) -> Result<Vec<Labels>> {
    let pages = Pages::of(tx, &widget.key).await?;
    let several = pages.count() > 1;
    Ok(several
        .then(|| pages.told(ALL_CHANGE))
        .into_iter()
        .collect())
}

/// The same as on the screen, once it is on no page.
fn going(pages: &Pages) -> Vec<Labels> {
    let mut all = vec![FOR_GOOD.into()];
    if pages.count() == 0 {
        all.push(NOWHERE.into());
    }
    all
}

async fn new_key(tx: &mut TenantTx, name: &str) -> Result<String> {
    Ok(sqlx::query_scalar("SELECT widgets.new_key($1)")
        .bind(name)
        .fetch_one(tx.conn())
        .await?)
}

/// What is asked before, whatever is changed.
pub async fn confirmation(tx: &mut TenantTx, site: &Site, key: &str) -> Result<Option<Labels>> {
    let Site::Element(element) = site else {
        return Ok(None);
    };
    let Some(widget) = own_widget(tx, element).await? else {
        return Ok(None);
    };
    let asked = match key {
        UPDATE | REMOVE_STEP => on_pages(tx, &widget).await?,
        DELETE => going(&Pages::of(tx, &widget.key).await?),
        _ => Vec::new(),
    };
    Ok((!asked.is_empty()).then(|| together(&asked)))
}

/// Its module is changed with it.
async fn enter(tx: &mut TenantTx, module: &str) -> Result<()> {
    match module {
        BASE => tx.context().require(crm_schemas::WRITE),
        _ => crm_schemas::enter_module(tx).await,
    }
}

/// What the grid gives, or what is wrong in it.
fn input_of(
    setting: &Setting<'_>,
    values: &Given,
    languages: &[Language],
) -> Result<(WidgetInput, settings::Read)> {
    let read = setting.read(values);
    let read = read.map_err(|refused| refused.error.on(refused.field))?;
    let input = WidgetInput {
        key: None,
        labels: crm_schemas::given_texts(values, "labels", languages),
        component: setting.component.key.clone(),
        object: setting.object.clone(),
        definition: read.definition.clone(),
    };
    Ok((input, read))
}

/// Where the grid has what is refused.
fn told_at(setting: &Setting<'_>, read: &settings::Read, error: Error) -> Error {
    match error.field().map(|field| setting.told_at(field, read)) {
        Some(field) => error.on(field),
        None => error,
    }
}

pub async fn build(
    tx: &mut TenantTx,
    components: &[Component],
    site: &Site,
    (key, values): (&str, &Given),
) -> Result<Option<Built>> {
    match (key, site) {
        (ADD, Site::Module { key: module, .. }) => {
            enter(tx, module).await?;
            let new = New::of(tx, components, module, values).await?;
            // Both are required.
            let setting = new.setting.ok_or(Error::NotFound)?;
            let languages = culture::languages(tx).await?;
            let (input, read) = input_of(&setting, values, &languages)?;
            let english = text(values, "labels.en").unwrap_or_default();
            let input = WidgetInput {
                key: Some(new_key(tx, english).await?),
                ..input
            };
            let made = store::create(tx, components, input).await;
            let made = made.map_err(|error| told_at(&setting, &read, error))?;
            Ok(Some(Built::Done {
                id: made.id,
                parts: setting.parts(&Definition::default(), &made.definition),
                note: Some(NOWHERE.into()),
            }))
        }
        (UPDATE, Site::Element(element)) => {
            uses::lock(tx).await?;
            let Some(widget) = own_widget(tx, element).await? else {
                return Ok(None);
            };
            enter(tx, block_of(&widget.object)).await?;
            let draft = Draft::of(tx, components, &widget, values).await?;
            if draft.is_placed && text(values, OBJECT) != Some(&widget.object) {
                return Err(Error::conflict(Reason::ObjectKept).on(OBJECT));
            }
            if let Some(wrong) = check_confirmed(&draft.consequences, values) {
                return Ok(Some(wrong));
            }
            let setting = &draft.setting;
            let (input, read) = input_of(setting, values, &Language::ALL)?;
            let made = store::update(tx, components, widget.id, None, input).await;
            let made = made.map_err(|error| told_at(setting, &read, error))?;
            let parts = setting.parts(&widget.definition, &made.definition);
            Ok(Some(Built::Done {
                id: made.id,
                parts,
                note: None,
            }))
        }
        (REMOVE_STEP, Site::Element(element)) => {
            uses::lock(tx).await?;
            let Some(widget) = own_widget(tx, element).await? else {
                return Ok(None);
            };
            enter(tx, block_of(&widget.object)).await?;
            if let Some(wrong) = check_confirmed(&on_pages(tx, &widget).await?, values) {
                return Ok(Some(wrong));
            }
            let mut definition = widget.definition.0;
            if let Some(Steps::Guards { steps, .. }) = &mut definition.steps {
                if steps.len() <= MIN_STEPS {
                    let (min, max) = (MIN_STEPS, check::MAX_STEPS);
                    return Err(Error::invalid(Reason::StepCount { min, max }).on(STEP));
                }
                steps.retain(|one| Some(one.key.as_str()) != text(values, STEP));
            }
            let input = WidgetInput {
                key: None,
                labels: widget.labels,
                component: widget.component,
                object: widget.object,
                definition,
            };
            let made = store::update(tx, components, widget.id, None, input).await?;
            Ok(Some(made.id.into()))
        }
        (DELETE, Site::Element(element)) => {
            uses::lock(tx).await?;
            let Some(widget) = own_widget(tx, element).await? else {
                return Ok(None);
            };
            enter(tx, block_of(&widget.object)).await?;
            let pages = Pages::of(tx, &widget.key).await?;
            if let Some(wrong) = check_confirmed(&going(&pages), values) {
                return Ok(Some(wrong));
            }
            store::delete(tx, widget.id).await?;
            Ok(Some(widget.id.into()))
        }
        _ => Ok(None),
    }
}

fn named(key: &str, labels: Labels) -> Value {
    json!({ "key": key, "labels": labels })
}

fn map(values: Value) -> Given {
    match values {
        Value::Object(values) => values,
        _ => Map::new(),
    }
}

/// What a widget is made of, place by place, then the pages that have it.
pub async fn detail(
    tx: &mut TenantTx,
    components: &[Component],
    element: &Element,
) -> Result<Option<Detail>> {
    let Some(widget) = own_widget(tx, element).await? else {
        return Ok(None);
    };
    let component = check::find(components, &widget.component)?;
    let offers = offers_of(tx, &widget.object).await?;
    let mut lines = Vec::new();
    for place in &component.places {
        for plug in widget
            .definition
            .places
            .get(&place.key)
            .into_iter()
            .flatten()
        {
            let of = named(&place.key, place.names.clone());
            let name = settings::name_of(plug, &offers);
            lines.push(json!({ "place": of, "name": name, "key": settings::code_of(plug) }));
        }
    }
    let steps = named("steps", STEPS_NAMES.into());
    lines.extend(
        steps_of(&widget.definition)
            .iter()
            .map(|step| json!({ "place": steps, "name": step.labels, "key": step.key })),
    );
    let pages = Pages::of(tx, &widget.key).await?;
    let seen = pages.seen.iter().map(|name| json!({ "name": name }));
    let placed = seen.chain(pages.hidden().map(|name| json!({ "name": name })));
    let name = || Column::new("name", NAME_NAMES, Told::Labels);
    let columns = vec![
        Column::new("place", PLACE_NAMES, Told::Named),
        name(),
        Column::new("key", KEY_NAMES, Told::Text),
    ];
    // What is told beside.
    let mut others = map(serde_json::to_value(&widget.definition.0).unwrap_or_default());
    others.remove("places");
    others.retain(|_, value| !value.is_null());
    let records = tx.records().await?;
    let mut records = records.iter();
    let object = records.find(|one| one.object.name == widget.object);
    let object = object.map(|one| named(&widget.object, one.object.names.into()));
    Ok(Some(Detail {
        columns: vec![
            Column::new(COMPONENT, FORM_NAMES, Told::Named),
            Column::new(OBJECT, OBJECT_NAMES, Told::Named),
            Column::new("settings", SETTINGS_NAMES, Told::Raw),
        ],
        values: map(json!({
            "component": named(&component.key, component.names.clone()),
            "object": object,
            "settings": others,
        })),
        sections: vec![
            section("content", CONTENT_NAMES, columns, lines),
            section("placed", PLACED_NAMES, vec![name()], placed.collect()),
        ],
        ..Detail::default()
    }))
}

fn section(key: &str, names: Names, columns: Vec<Column>, lines: Vec<Value>) -> Part {
    let lines: Vec<_> = lines
        .into_iter()
        .map(|values| Line {
            id: None,
            values: map(values),
        })
        .collect();
    let total = i64::try_from(lines.len()).unwrap_or(i64::MAX);
    Part {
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
