//! The widgets that the modules of a tenant bring. They are only offered to the
//! screens of others: people place them.

use std::collections::HashMap;

use crm_kernel::culture::Labels;
use crm_kernel::{DeliveredWidget, Result, SettingsState, TenantTx, WidgetDelivery};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::model::{Kept, Widget, WidgetInput};
use crate::{LAYOUTS, PAGES, WIDGETS, layout, pages};

const SET: [&str; 4] = ["labels", "component", "object", "definition"];

fn rows<'a>(state: &'a SettingsState, table: &str) -> &'a [Value] {
    state.get(table).map_or(&[], Vec::as_slice)
}

fn labels(row: &Value) -> Labels {
    Labels::deserialize(&row["labels"]).unwrap_or_default()
}

/// What a version brings and corrects, by module. What was archived and is back is
/// brought too.
pub async fn widgets(
    tx: &mut TenantTx,
    before: &SettingsState,
    after: &SettingsState,
) -> Result<Vec<WidgetDelivery>> {
    if rows(after, WIDGETS).is_empty() {
        return Ok(Vec::new());
    }
    let (before, after) = (crm_schemas::present(before), crm_schemas::present(after));
    let placed = placed(tx, &after).await?;
    let mut all = Vec::new();
    for (module, names) in crm_schemas::modules_in(&after) {
        let mut delivery = WidgetDelivery {
            labels: names,
            added: Vec::new(),
            corrected: Vec::new(),
        };
        for widget in rows(&after, WIDGETS) {
            let object = widget["object"].as_str().unwrap_or_default();
            if crm_schemas::module_of(object) != Some(&module) {
                continue;
            }
            let mut known = rows(&before, WIDGETS).iter();
            let known = known.find(|was| was["id"] == widget["id"]);
            let into = match known {
                None => &mut delivery.added,
                Some(was) if SET.iter().any(|key| was[key] != widget[key]) => {
                    &mut delivery.corrected
                }
                Some(_) => continue,
            };
            let key = widget["key"].as_str().unwrap_or_default();
            into.push(DeliveredWidget {
                labels: labels(widget),
                screens: placed.get(key).cloned().unwrap_or_default(),
            });
        }
        if !delivery.added.is_empty() || !delivery.corrected.is_empty() {
            all.push(delivery);
        }
    }
    Ok(all)
}

/// Names of the screens that have each widget, by its key.
async fn placed(tx: &mut TenantTx, state: &SettingsState) -> Result<HashMap<String, Vec<Labels>>> {
    let screens = tx.screens().await?;
    let name_of = |screen: &str| {
        if pages::is_page(screen) {
            let mut pages = rows(state, PAGES).iter();
            return pages
                .find(|page| pages::screen_of(page) == screen)
                .map(labels);
        }
        crm_schemas::object_in(state, screen).or_else(|| {
            let known = layout::screen(&screens, screen).ok()?;
            Some(known.screen.names.into())
        })
    };
    let mut placed: HashMap<String, Vec<Labels>> = HashMap::new();
    for row in rows(state, LAYOUTS) {
        let Ok(kept) = Kept::deserialize(&row["definition"]) else {
            continue;
        };
        let Some(name) = row["screen"].as_str().and_then(name_of) else {
            continue;
        };
        let sections = kept.whole().sections.unwrap_or_default();
        let mut keys: Vec<_> = layout::placed(&sections)
            .into_iter()
            .map(|placed| placed.widget.clone())
            .collect();
        keys.sort();
        keys.dedup();
        for key in keys {
            placed.entry(key).or_default().push(name.clone());
        }
    }
    Ok(placed)
}

/// What a widget of a module was in some settings, if it is not the same any more.
pub fn former(state: &SettingsState, widget: &Widget) -> Option<WidgetInput> {
    let was = rows(state, WIDGETS).iter().find(|row| {
        let id = row["id"].as_str().and_then(|id| id.parse::<Uuid>().ok());
        id == Some(widget.id)
    })?;
    crm_schemas::module_of(was["object"].as_str()?)?;
    let set = SET.map(|key| (key.to_owned(), was[key].clone()));
    let was = WidgetInput::deserialize(Value::Object(set.into_iter().collect())).ok()?;
    let now = json!({ "labels": widget.labels, "component": widget.component,
                      "object": widget.object, "definition": widget.definition });
    (json!(was) != now).then_some(was)
}
