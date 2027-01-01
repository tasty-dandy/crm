//! What can be done from the page of a record, of what people arrange there: its « Button »
//! widgets, and arranging it. See [`crm_kernel::deeds`].

use crm_kernel::culture::{Labels, Names};
use crm_kernel::deeds::{Asks, Deed, Done, Place};
use crm_kernel::fields::{Field, Kind};
use crm_kernel::records::{self, Values};
use crm_kernel::screens::ScreenType;
use crm_kernel::{Error, Reason as Common, Result, TenantTx, settings_lock, views};
use crm_schemas::WRITE;
use serde_json::{Map, json};
use uuid::Uuid;

use crate::button::{ButtonView, Press};
use crate::component::Component;
use crate::data::Data;
use crate::model::{Layout, LayoutInput};
use crate::page::{ItemView, SectionView, WidgetView};
use crate::{Reason, button, forms, layout, model, page, routes, store};

/// Starts the key of a button, before its own on the screen.
const BUTTON: &str = "button_";
/// Starts that of what adds a record from a widget, before its own.
const NEW: &str = "new_";
const CUSTOMIZE: &str = "customize";
pub const RESET: &str = "reset_layout";

const CUSTOMIZES: Names = Names::new(
    "Personnaliser la fiche",
    "Customise this page",
    "Personalizar la ficha",
    "Seite anpassen",
    "Personalizzare la scheda",
);
const RESETS: Names = Names::new(
    "Revenir à la fiche de départ",
    "Back to the original page",
    "Volver a la ficha inicial",
    "Zurück zur ursprünglichen Seite",
    "Tornare alla scheda iniziale",
);
pub const RESETS_ALL: Names = Names::new(
    "La fiche reprend tout de suite son rangement d'origine, pour toute l'entreprise. Aucun widget n'est supprimé.",
    "The page goes back to its original layout at once, for the whole company. No widget is deleted.",
    "La ficha recupera de inmediato su disposición original, para toda la empresa. No se elimina ningún widget.",
    "Die Seite bekommt sofort ihre ursprüngliche Anordnung zurück, für das ganze Unternehmen. Kein Widget wird gelöscht.",
    "La scheda riprende subito la sua disposizione originale, per tutta l'azienda. Nessun widget viene eliminato.",
);
const SECTIONS: Names = Names::new("Sections", "Sections", "Secciones", "Abschnitte", "Sezioni");
const REMOVED: Names = Names::new(
    "Ce qui est retiré de la fiche",
    "What is taken off the page",
    "Lo que se quita de la ficha",
    "Was von der Seite entfernt ist",
    "Ciò che è tolto dalla scheda",
);
const WIDGETS: Names = Names::new(
    "Widgets à créer ou à changer",
    "Widgets to add or change",
    "Widgets que crear o cambiar",
    "Widgets zum Anlegen oder Ändern",
    "Widget da creare o modificare",
);

/// How the rules of the company name a press on this widget, wherever it is placed: see
/// [`crm_kernel::acts`].
pub fn act_of(widget: &str) -> String {
    format!("{BUTTON}{widget}")
}

/// The buttons that can be pressed from a type of record.
pub async fn acts(tx: &mut TenantTx, object: &str) -> Result<Vec<(String, Labels)>> {
    let mut widgets = store::all(tx).await?;
    widgets.retain(|widget| widget.object == object && widget.definition.button.is_some());
    let told = widgets.into_iter();
    Ok(told.map(|one| (act_of(&one.key), one.labels)).collect())
}

/// Whether the record lets it be pressed now is not in it. `widget`: its key on the screen.
pub fn press(widget: &str, names: &Labels, pause: Option<&Common>) -> Deed {
    Deed::new(format!("{BUTTON}{widget}"), names.clone(), pause)
}

/// To arrange a page, then to have it as it comes, if it is not.
pub async fn of_layout(tx: &mut TenantTx, layout: &Layout) -> Result<(Option<Deed>, Option<Deed>)> {
    let locked = settings_lock(tx).await?.any;
    let locked = locked.map(|_| Common::SettingsLocked);
    let deed = |key: &str, names: Names| {
        let refused = tx.context().require(WRITE).err();
        let deed = Deed::new(key, names, locked.as_ref());
        Deed {
            is_allowed: refused.is_none(),
            off: deed.off.or(refused),
            ..deed
        }
    };
    let reset = layout.version.is_some().then(|| deed(RESET, RESETS));
    Ok((Some(deed(CUSTOMIZE, CUSTOMIZES)), reset))
}

/// The page of a type of record.
fn page_of<'a>(screens: &'a [ScreenType], place: &Place) -> Option<&'a ScreenType> {
    let mut screens = screens.iter();
    screens.find(|one| one.page.is_none() && one.screen.object == Some(place.object()))
}

pub async fn at(
    tx: &mut TenantTx,
    standard: &'static [Component],
    place: &Place,
) -> Result<Vec<Deed>> {
    if place.on.is_none_or(|one| one.closed) {
        return Ok(Vec::new());
    }
    let screens = tx.screens().await?;
    let Some(screen) = page_of(&screens, place) else {
        return Ok(Vec::new());
    };
    let mut all = Vec::new();
    if let Some(record) = place.open() {
        for one in placed(tx, standard, screen, record).await? {
            all.push(match one {
                Placed::Button(_, view) => {
                    let mut deed = view.action;
                    if !view.met && deed.off.is_none() {
                        let otherwise = view.otherwise;
                        deed.off = Some(Error::conflict(Reason::ConditionUnmet { otherwise }));
                    }
                    deed
                }
                Placed::Adds(adds) => Deed::new(
                    format!("{NEW}{}", adds.widget),
                    adds.labels,
                    place.pause.as_ref(),
                ),
            });
        }
    }
    let layout = layout::get(tx, screen).await?;
    let (customize, reset) = of_layout(tx, &layout).await?;
    all.extend(customize);
    all.extend(reset);
    Ok(all)
}

/// What someone can do with a widget.
enum Placed {
    /// Its key on the screen.
    Button(String, ButtonView),
    Adds(Adds),
}

/// It makes one more of its records, linked to the one of the page.
struct Adds {
    /// Its key on the screen.
    widget: String,
    labels: Labels,
    object: String,
    /// The property that links them.
    field: String,
}

/// Those that the person sees on the page of this record, in its order.
async fn placed(
    tx: &mut TenantTx,
    standard: &'static [Component],
    screen: &ScreenType,
    record: Uuid,
) -> Result<Vec<Placed>> {
    let sections = layout::get(tx, screen).await?.sections;
    let placed = layout::placed(&sections);
    let widgets = layout::widgets_of(tx, &sections).await?;
    let does_something = |one: &&&model::Placed| {
        let widget = widgets.get(&one.widget);
        widget.is_some_and(|one| one.definition.button.is_some() || one.definition.adds.is_some())
    };
    if !placed.iter().any(|one| does_something(&one)) {
        return Ok(Vec::new());
    }
    let is_button = |key: &str| {
        let mut placed = placed.iter().filter(|one| one.key == key);
        placed.any(|one| {
            let widget = widgets.get(&one.widget);
            widget.is_some_and(|widget| widget.definition.button.is_some())
        })
    };
    let ctx = tx.context().clone();
    let components = forms::with_standard(tx, standard).await?;
    let page = page::of(tx, &ctx, &components, screen, Some(record), false).await?;
    let mut shown = Vec::new();
    widgets_in(&page.sections, &mut shown);
    let mut found = Vec::new();
    for widget in shown {
        let key = &widget.key;
        if is_button(key) {
            let data = page::data(tx, &ctx, &components, screen, key, Some(record)).await?;
            if let Data::Button { button: Some(view) } = data {
                found.push(Placed::Button(key.clone(), view));
            }
        } else if let Some(adds) = &widget.adds
            && let Some(field) = &adds.field
        {
            found.push(Placed::Adds(Adds {
                widget: key.clone(),
                labels: adds.labels.clone(),
                object: widget.object.clone(),
                field: format!("extended.{field}"),
            }));
        }
    }
    Ok(found)
}

/// The one that adds records, under this key.
async fn adding(
    tx: &mut TenantTx,
    standard: &'static [Component],
    screen: &ScreenType,
    (record, widget): (Uuid, &str),
) -> Result<Adds> {
    let all = placed(tx, standard, screen, record).await?.into_iter();
    let mut found = all.filter_map(|one| match one {
        Placed::Adds(adds) if adds.widget == widget => Some(adds),
        _ => None,
    });
    found.next().ok_or(Error::NotFound)
}

/// In the order of the page.
fn widgets_in<'a>(sections: &'a [SectionView], found: &mut Vec<&'a WidgetView>) {
    for section in sections {
        for item in &section.content {
            match item {
                ItemView::Section(section) => widgets_in(std::slice::from_ref(section), found),
                ItemView::Widget(widget) => found.push(widget),
                ItemView::Supplied(_) | ItemView::Link(_) | ItemView::List(_) => {}
            }
        }
        for tab in &section.tabs {
            widgets_in(&tab.sections, found);
        }
    }
}

pub async fn asks(
    tx: &mut TenantTx,
    standard: &'static [Component],
    place: &Place,
    key: &str,
) -> Result<Option<Asks>> {
    let screens = tx.screens().await?;
    let Some(screen) = page_of(&screens, place) else {
        return Ok(None);
    };
    if let (Some(widget), Some(record)) = (key.strip_prefix(BUTTON), place.open()) {
        let all = placed(tx, standard, screen, record).await?.into_iter();
        let mut found = all.filter_map(|one| match one {
            Placed::Button(key, view) if key == widget => Some(view),
            _ => None,
        });
        let view = found.next().ok_or(Error::NotFound)?;
        return pressing(tx, screen, widget, &view).await.map(Some);
    }
    if let (Some(widget), Some(record)) = (key.strip_prefix(NEW), place.open()) {
        let adds = adding(tx, standard, screen, (record, widget)).await?;
        let made = views::record(tx, &adds.object).await?;
        let mut asks = crm_schemas::new_record(tx, &made).await?;
        // It is linked to this one: nobody has to say it.
        asks.fields.retain(|field| field.key != adds.field);
        asks.later.retain(|field| field.key != adds.field);
        return Ok(Some(asks));
    }
    if ![CUSTOMIZE, RESET].contains(&key) || place.on.is_none() {
        return Ok(None);
    }
    let layout = layout::get(tx, screen).await?;
    // Nobody arranged it yet: whoever does first wins.
    let version = Some(layout.version.unwrap_or_default());
    if key == RESET {
        return Ok(Some(Asks {
            confirmation: Some(RESETS_ALL.into()),
            version,
            ..Asks::default()
        }));
    }
    let any = |key: &str, names: Names| Field::new(key, names, Kind::Any);
    let start = [
        ("sections".to_owned(), json!(layout.sections)),
        ("removed".to_owned(), json!(layout.removed)),
    ];
    Ok(Some(Asks {
        fields: vec![
            any("sections", SECTIONS).required(),
            any("removed", REMOVED),
            any("widgets", WIDGETS),
        ],
        start: Map::from_iter(start),
        version,
        ..Asks::default()
    }))
}

/// What a button asks: whether the person is sure, and the fields of its event that they
/// fill in.
async fn pressing(
    tx: &mut TenantTx,
    screen: &ScreenType,
    widget: &str,
    view: &ButtonView,
) -> Result<Asks> {
    let event = page::button_at(tx, screen, widget).await?.event;
    let fields = button::asked(tx, &event, &view.asks).await?;
    let question = view.question.as_deref().map(Labels::in_every_language);
    let question = question.unwrap_or_else(|| view.action.names.clone());
    Ok(Asks {
        fields,
        confirmation: view.confirm.then_some(question),
        ..Asks::default()
    })
}

pub async fn act(
    tx: &mut TenantTx,
    standard: &'static [Component],
    place: &Place,
    key: &str,
    values: &Values,
) -> Result<Option<Done>> {
    let Some(on) = place.on else {
        return Ok(None);
    };
    let screens = tx.screens().await?;
    let Some(screen) = page_of(&screens, place) else {
        return Ok(None);
    };
    let ctx = tx.context().clone();
    let components = forms::with_standard(tx, standard).await?;
    if let Some(widget) = key.strip_prefix(BUTTON) {
        let given = values.iter().filter_map(|(key, value)| {
            let key = crm_schemas::property_key(key)?;
            (!value.is_null()).then(|| (key.to_owned(), value.clone()))
        });
        let press = Press {
            id: Uuid::now_v7(),
            values: given.collect(),
        };
        page::press(tx, &ctx, &components, screen, widget, on.id, press).await?;
    } else if let Some(widget) = key.strip_prefix(NEW) {
        let adds = adding(tx, standard, screen, (on.id, widget)).await?;
        let mut values = values.clone();
        values.insert(adds.field, json!(on.id));
        let id = records::create(tx, &adds.object, &crm_schemas::record_values(&values)).await?;
        let object = adds.object;
        return Ok(Some(Done { object, id }));
    } else if key == CUSTOMIZE {
        ctx.require(WRITE)?;
        let version = layout::get(tx, screen).await?.version;
        let input = LayoutInput {
            version,
            sections: read(values, "sections")?,
            removed: read(values, "removed")?,
            widgets: read(values, "widgets")?,
        };
        routes::check_rights(tx, &ctx, &input.widgets).await?;
        layout::save(tx, &components, screen, input).await?;
    } else if key == RESET {
        ctx.require(WRITE)?;
        let version = layout::get(tx, screen).await?.version;
        layout::reset(tx, screen, version.ok_or(Error::NotFound)?).await?;
    } else {
        return Ok(None);
    }
    Ok(Some(Done {
        object: place.object().to_owned(),
        id: on.id,
    }))
}

/// A part of a layout, as its API has it. The error says what is wrong in it.
fn read<T: serde::de::DeserializeOwned + Default>(values: &Values, key: &str) -> Result<T> {
    let value = values.get(key).filter(|value| !value.is_null());
    let Some(value) = value else {
        return Ok(T::default());
    };
    T::deserialize(value).map_err(|error| {
        let detail = error.to_string();
        Error::invalid(Reason::LayoutFormat { detail }).on(key)
    })
}
