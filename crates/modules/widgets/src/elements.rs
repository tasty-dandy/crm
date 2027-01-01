//! What « Modules » has of the screens: pages, widgets, and the looks written by the company.

use crm_kernel::culture::{Labels, Language};
use crm_kernel::elements::{self, Element, IN_A_MODULE, Kind, Row, fixed_id};
use crm_kernel::{Result, TenantTx};
use crm_schemas::block_of;

use crate::{PAGES, WIDGETS, forms::FORMS, store};

pub async fn all(tx: &mut TenantTx) -> Result<Vec<Element>> {
    let mut all = of_records(tx).await?;
    all.extend(elements::rows(tx, Kind::Page, PAGES, IN_A_MODULE).await?);
    // It is in the module of the records that it shows.
    let widget = Row {
        module: "object",
        archived_at: store::HIDDEN_AT,
        ..IN_A_MODULE
    };
    let widgets = elements::rows(tx, Kind::Widget, WIDGETS, widget).await?;
    all.extend(widgets.into_iter().map(|widget| Element {
        module: widget.module.map(|object| block_of(&object).to_owned()),
        ..widget
    }));
    all.extend(elements::rows(tx, Kind::Form, FORMS, IN_A_MODULE).await?);
    Ok(all)
}

/// The page of the records of each type: nobody made it, and it has no row.
async fn of_records(tx: &mut TenantTx) -> Result<Vec<Element>> {
    let screens = tx.screens().await?;
    let pages = screens.iter().filter(|screen| screen.page.is_none());
    let pages = pages.filter_map(|one| Some((one.screen, one.screen.object?)));
    let pages = pages.map(|(screen, object)| Element {
        id: fixed_id(Kind::Page.told().key, screen.key),
        table: None,
        kind: Kind::Page,
        key: Some(screen.key.to_owned()),
        labels: Labels::in_each(|language| of_record(language, screen.names.get(language))),
        module: Some(block_of(object).to_owned()),
        supplied: true,
        archived_at: None,
    });
    Ok(pages.collect())
}

/// As the screen says it.
fn of_record(language: Language, name: &str) -> String {
    match language {
        Language::Fr => format!("Fiche « {name} »"),
        Language::En => format!("“{name}” record"),
        Language::Es => format!("Ficha «{name}»"),
        Language::De => format!("Eintrag „{name}“"),
        Language::It => format!("Scheda «{name}»"),
    }
}
