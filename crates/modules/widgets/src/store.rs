use std::collections::HashMap;

use crm_guards::{Catalogue, GUARD};
use crm_kernel::culture;
use crm_kernel::measures::{self, OF_STEP, OF_WORKFLOW};
use crm_kernel::structure::MODULE;
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{Context, Error, Result, SettingsState, TenantTx, events};
use crm_schemas::{SENT, block_of};
use serde_json::Value;
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use uuid::Uuid;

use crate::component::Component;
use crate::forms::{self, FORM};
use crate::model::{
    Definition, LastChange, Plug, Steps, Widget, WidgetChange, WidgetDetail, WidgetInput,
};
use crate::offer::{self, Offer};
use crate::{Reason, WIDGET, button, check, layout, objects, pages, reach, widget_building};

const COLUMNS: &str = "id, key, labels, component, object, definition,
     md5(concat_ws(' ', labels, component, object, definition)) AS version";

/// Not those of what is archived, nor those with one of its forms,
/// or that send one of its events.
const SHOWN: &str = "NOT schemas.is_archived(object) AND NOT schemas.is_archived(component)
     AND NOT coalesce(schemas.is_archived(definition #>> '{button,event}'), false)";

/// When those that are not [`SHOWN`] went away.
pub const HIDDEN_AT: &str = "coalesce(schemas.archived_at(object), schemas.archived_at(component),
     schemas.archived_at(definition #>> '{button,event}'))";

pub async fn all(tx: &mut TenantTx) -> Result<Vec<Widget>> {
    Ok(sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM widgets.widgets WHERE {SHOWN} ORDER BY id"
    )))
    .fetch_all(tx.conn())
    .await?)
}

/// Those that have these keys, by key.
pub async fn by_key(tx: &mut TenantTx, keys: &[String]) -> Result<HashMap<String, Widget>> {
    if keys.is_empty() {
        return Ok(HashMap::new());
    }
    let widgets: Vec<Widget> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM widgets.widgets WHERE key = ANY ($1) AND {SHOWN}"
    )))
    .bind(keys)
    .fetch_all(tx.conn())
    .await?;
    let widgets = widgets.into_iter();
    Ok(widgets.map(|widget| (widget.key.clone(), widget)).collect())
}

pub async fn get(tx: &mut TenantTx, id: Uuid) -> Result<Widget> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM widgets.widgets WHERE id = $1 AND {SHOWN}"
    )))
    .bind(id)
    .fetch_optional(tx.conn())
    .await?
    .ok_or(Error::NotFound)
}

/// With the screens that have them, among those that the person may know.
pub async fn details(
    tx: &mut TenantTx,
    ctx: &Context,
    widgets: Vec<Widget>,
) -> Result<Vec<WidgetDetail>> {
    let layouts = layout::all(tx).await?;
    let mut screens = tx.screens().await?.to_vec();
    screens.retain(|screen| screen.page.is_none_or(|page| pages::is_known(ctx, page)));
    // One for each module, whatever the number of its widgets.
    let mut locks = HashMap::new();
    let mut all = Vec::with_capacity(widgets.len());
    for widget in widgets {
        let module = block_of(&widget.object);
        if !locks.contains_key(module) {
            let lock = crm_schemas::lock_of(tx, module).await?;
            locks.insert(module.to_owned(), lock);
        }
        let used_by = layout::with_widget(&layouts, &screens, &widget.key);
        let shown: Vec<_> = used_by.iter().map(|page| page.labels.clone()).collect();
        let actions = widget_building::told(locks[module].as_ref(), &shown);
        all.push(WidgetDetail {
            widget,
            used_by,
            actions,
        });
    }
    Ok(all)
}

fn setting(key: &str) -> Setting<'_> {
    Setting {
        kind: WIDGET,
        within: "",
        key,
    }
}

/// What it shows, checked and cleaned up. What it relies on stays until the end of
/// the transaction.
async fn checked(
    tx: &mut TenantTx,
    components: &[Component],
    input: WidgetInput,
) -> Result<WidgetInput> {
    uses::lock(tx).await?;
    let language = culture::reference(tx).await?.language();
    let labels = input.labels.validated("labels", language)?;
    let (component, object) = (&input.component, &input.object);
    let definition = check_definition(tx, components, component, object, input.definition).await?;
    Ok(WidgetInput {
        labels,
        definition,
        ..input
    })
}

/// The same for what may not be saved.
pub async fn check_definition(
    tx: &mut TenantTx,
    components: &[Component],
    component: &str,
    object: &str,
    mut definition: Definition,
) -> Result<Definition> {
    let language = culture::reference(tx).await?.language();
    let component = check::find(components, component)?;
    reach::check(tx, object, &component.key, definition.event()).await?;
    let catalogue = Catalogue::load(tx).await?;
    let record = catalogue.record(object);
    record.map_err(|reason| Error::invalid(reason).on("object"))?;
    let offers = offer::of(&catalogue, object);
    check::definition(component, object, &offers, &mut definition, language)?;
    if let Some(button) = &mut definition.button {
        let checked = button::check(tx, &catalogue, object, button, language).await;
        checked.map_err(|error| error.within("definition.button"))?;
    }
    crm_guards::check_all(tx, object, &guards(&definition)).await?;
    Ok(definition)
}

/// Settings that were kept before the right to press a button was that of its event.
pub fn upgrade(state: &mut SettingsState) {
    let mut given: HashMap<String, Vec<Value>> = HashMap::new();
    for widget in state.get_mut("widgets.widgets").into_iter().flatten() {
        let Some(button) = widget["definition"]["button"].as_object_mut() else {
            continue;
        };
        let roles = button.remove("roles");
        let event = button.get("event").and_then(Value::as_str);
        if let (Some(Value::Array(roles)), Some(event)) = (roles, event) {
            let key = event.rsplit(':').next().unwrap_or_default().to_owned();
            given.entry(key).or_default().extend(roles);
        }
    }
    for event in state.get_mut("schemas.events").into_iter().flatten() {
        let roles = event["key"].as_str().and_then(|key| given.remove(key));
        if let (Some(mut roles), Some(event)) = (roles, event.as_object_mut()) {
            roles.extend(
                event
                    .get("roles")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .cloned(),
            );
            roles.sort_by_key(ToString::to_string);
            roles.dedup();
            event.insert("roles".to_owned(), Value::Array(roles));
        }
    }
}

/// The guards that a widget has, with where they are.
pub fn guards(definition: &Definition) -> Vec<(String, &str)> {
    let mut guards = Vec::new();
    if let Some(key) = &definition.guard {
        guards.push(("definition.guard".to_owned(), key.as_str()));
    }
    if let Some(key) = definition.button.as_ref().and_then(|b| b.guard.as_deref()) {
        guards.push(("definition.button.guard".to_owned(), key));
    }
    if let Some(Steps::Guards { steps, .. }) = &definition.steps {
        guards.extend(steps.iter().enumerate().map(|(i, step)| {
            let path = format!("definition.steps.steps[{i}].guard");
            (path, step.guard.as_str())
        }));
    }
    guards
}

pub async fn create(
    tx: &mut TenantTx,
    components: &[Component],
    input: WidgetInput,
) -> Result<Widget> {
    let input = checked(tx, components, input).await?;
    if let Some(key) = &input.key {
        if !crm_schemas::is_key(key) {
            return Err(Error::invalid(Reason::ElementKeyFormat).on("key"));
        }
        if is_taken(tx, key).await? {
            let key = key.clone();
            return Err(Error::conflict(Reason::WidgetKeyTaken { key }).on("key"));
        }
    }
    let language = culture::reference(tx).await?.language();
    let saved: Widget = sqlx::query_as(AssertSqlSafe(format!(
        "INSERT INTO widgets.widgets (id, key, labels, component, object, definition)
         VALUES ($1, COALESCE($2, widgets.new_key($3)), $4, $5, $6, $7) RETURNING {COLUMNS}"
    )))
    .bind(Uuid::now_v7())
    .bind(&input.key)
    .bind(input.labels.get(language))
    .bind(Json(&input.labels))
    .bind(&input.component)
    .bind(&input.object)
    .bind(Json(&input.definition))
    .fetch_one(tx.conn())
    .await?;
    events::record(tx, objects::WIDGET_CREATED, saved.id).await?;
    Ok(saved)
}

/// One that is archived keeps its key.
async fn is_taken(tx: &mut TenantTx, key: &str) -> Result<bool> {
    let query = "SELECT EXISTS (SELECT FROM widgets.widgets WHERE key = $1)";
    Ok(sqlx::query_scalar(query)
        .bind(key)
        .fetch_one(tx.conn())
        .await?)
}

/// Those that cannot be used as they are.
pub async fn unsound(tx: &mut TenantTx, components: &[Component]) -> Result<Vec<Usage>> {
    let mut unsound = Vec::new();
    for widget in all(tx).await? {
        let input = WidgetInput {
            key: None,
            labels: widget.labels.clone(),
            component: widget.component,
            object: widget.object,
            definition: widget.definition.0,
        };
        match checked(tx, components, input).await {
            Ok(_) => {}
            Err(Error::Database(error)) => return Err(Error::Database(error)),
            Err(_) => unsound.push(Usage {
                object: WIDGET,
                id: widget.id,
                labels: widget.labels,
            }),
        }
    }
    Ok(unsound)
}

/// With a screen that is being saved, which is checked afterwards.
pub async fn save_with(
    tx: &mut TenantTx,
    components: &[Component],
    change: WidgetChange,
) -> Result<Widget> {
    match change {
        WidgetChange::New { mut widget } => {
            if let Some(key) = &widget.key {
                let taken = is_taken(tx, key).await?;
                widget.key = widget.key.filter(|_| !taken);
            }
            create(tx, components, widget).await
        }
        WidgetChange::Changed {
            id,
            version,
            widget,
        } => {
            check_version(tx, id, &version).await?;
            change_one(tx, components, id, widget).await
        }
    }
}

/// Refuses if someone changed it since it was read. Nobody does until the end.
async fn check_version(tx: &mut TenantTx, id: Uuid, version: &str) -> Result<()> {
    uses::lock(tx).await?;
    let now = get(tx, id).await?;
    if now.version == version {
        return Ok(());
    }
    let by = author(tx, id).await?;
    Err(Error::conflict(Reason::WidgetChanged { key: now.key, by }))
}

/// When a setting was changed last, and by whom.
pub async fn last_change(tx: &mut TenantTx, id: Uuid) -> Result<Option<LastChange>> {
    let last = events::history(tx, id, None, 1).await?;
    Ok(last.into_iter().next().map(|event| LastChange {
        at: event.occurred_at,
        by: event.actor_name,
    }))
}

/// Name of the person who changed a setting last.
pub async fn author(tx: &mut TenantTx, id: Uuid) -> Result<Option<String>> {
    Ok(last_change(tx, id).await?.and_then(|last| last.by))
}

/// The screens that have it change too: they are checked again. Its key stays.
pub async fn update(
    tx: &mut TenantTx,
    components: &[Component],
    id: Uuid,
    version: Option<String>,
    input: WidgetInput,
) -> Result<Widget> {
    if let Some(version) = version {
        check_version(tx, id, &version).await?;
    }
    let saved = change_one(tx, components, id, input).await?;
    layout::check_with_widget(tx, components, &saved.key).await?;
    Ok(saved)
}

async fn change_one(
    tx: &mut TenantTx,
    components: &[Component],
    id: Uuid,
    input: WidgetInput,
) -> Result<Widget> {
    let input = checked(tx, components, input).await?;
    get(tx, id).await?;
    let saved: Widget = sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE widgets.widgets SET labels = $2, component = $3, object = $4, definition = $5
         WHERE id = $1 RETURNING {COLUMNS}"
    )))
    .bind(id)
    .bind(Json(&input.labels))
    .bind(&input.component)
    .bind(&input.object)
    .bind(Json(&input.definition))
    .fetch_one(tx.conn())
    .await?;
    events::record(tx, objects::WIDGET_UPDATED, id).await?;
    Ok(saved)
}

pub async fn delete(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    let widget = get(tx, id).await?;
    uses::check_none(tx, setting(&widget.key)).await?;
    sqlx::query("DELETE FROM widgets.widgets WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(tx, objects::WIDGET_DELETED, id).await
}

/// Keeps a widget that a change of its form changed.
pub async fn put_back(tx: &mut TenantTx, widget: Widget) -> Result<()> {
    sqlx::query("UPDATE widgets.widgets SET definition = $2 WHERE id = $1")
        .bind(widget.id)
        .bind(&widget.definition)
        .execute(tx.conn())
        .await?;
    events::record(tx, objects::WIDGET_UPDATED, widget.id).await
}

/// Kind of a property among the settings that others use.
pub const PROPERTY: &str = "schema.field";

/// The widgets that rely on a property, on a guard, on a form, on an event, or on
/// what a module needs.
pub async fn relying_on(tx: &mut TenantTx, setting: &Setting<'_>) -> Result<Vec<Usage>> {
    if !matches!(
        setting.kind,
        PROPERTY | GUARD | FORM | SENT | MODULE | OF_WORKFLOW | OF_STEP
    ) {
        return Ok(Vec::new());
    }
    let widgets = all(tx).await?;
    if widgets.is_empty() {
        return Ok(Vec::new());
    }
    let form = forms::component_of(setting.within, setting.key);
    let catalogue = Catalogue::load(tx).await?;
    let mut offers: HashMap<&str, Vec<Offer>> = HashMap::new();
    for widget in &widgets {
        let of = || offer::of(&catalogue, &widget.object);
        offers.entry(&widget.object).or_insert_with(of);
    }
    let relies = |widget: &&Widget| {
        let definition = &widget.definition.0;
        if matches!(setting.kind, OF_WORKFLOW | OF_STEP) {
            return information(definition).any(|key| measures::relies_on(key, None, setting));
        }
        if setting.kind == FORM {
            return widget.component == form;
        }
        if setting.kind == MODULE {
            let event = definition.event();
            return reach::relies(&widget.object, &widget.component, event, setting);
        }
        let button = definition.button.as_ref();
        if button.is_some_and(|b| {
            b.sends(setting) || b.has_property(&catalogue, &widget.object, setting)
        }) {
            return true;
        }
        if setting.kind == GUARD {
            return guards(definition)
                .iter()
                .any(|(_, key)| *key == setting.key);
        }
        information(definition).any(|key| {
            let offer = offer::find(&offers[widget.object.as_str()], key).ok();
            let properties = offer.map(|offer| offer.property.iter().chain(&offer.ticked));
            properties
                .into_iter()
                .flatten()
                .any(|property| property.target == setting.within && property.key == setting.key)
        })
    };
    let usage = |widget: &Widget| Usage {
        object: WIDGET,
        id: widget.id,
        labels: widget.labels.clone(),
    };
    Ok(widgets.iter().filter(relies).map(usage).collect())
}

/// Keys of all the information that a widget reads.
fn information(definition: &Definition) -> impl Iterator<Item = &str> {
    let plugged = definition.places.values().flatten();
    let plugged = plugged.filter_map(|plug| match plug {
        Plug::Information { key } => Some(key.as_str()),
        Plug::Calculation { of, .. } => of.as_deref(),
        Plug::Text { .. } => None,
    });
    let sorted = definition.sort.iter().map(|sort| sort.information.as_str());
    let steps = definition.steps.iter().filter_map(|steps| match steps {
        Steps::Choice { information } => Some(information.as_str()),
        Steps::Guards { .. } => None,
    });
    plugged.chain(sorted).chain(steps)
}
