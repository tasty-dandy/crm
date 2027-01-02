//! Widgets: what each tenant puts on its screens, without any code.
//!
//! - A [`Component`] comes with the program: it draws something, and tells the
//!   places where information goes. Nothing here knows any of them: a new one is
//!   only added to the list given to [`Widgets`].
//! - A tenant can write some too, in its modules: see `forms`.
//! - A widget is a setting: a component, a type of record, and what goes in each
//!   place. It does not know where it is shown.
//! - A layout is a setting too: the sections of a screen, and the widgets in them.
//!   Each has the relations to follow from the record of the screen.
//! - A page is a screen that the tenant made in one of its modules: see `pages`.
//! - A report is a table, placed on a screen of the program: see `reports`.
//!
//! A module only declares its screens ([`crm_kernel::screens`]). What is read comes
//! from what the modules declare of their records, through the catalogue that the
//! guards already use: nothing is declared twice, and nobody writes a query.
//!
//! What a person may not see never leaves, at any step of a path: see `path.rs`.

mod aside;
mod button;
mod check;
mod component;
mod data;
mod delivered;
mod does;
mod elements;
mod forms;
mod layout;
mod model;
mod objects;
mod offer;
mod page;
mod page_building;
mod pages;
mod part_board;
mod part_building;
mod part_settings;
mod part_words;
mod path;
mod rail;
mod reach;
pub mod reading;
mod reason;
mod reports;
mod routes;
mod sheet;
mod store;
mod widget_building;
mod widget_settings;
mod widget_words;

use axum::Router;
use crm_kernel::building::{Built, Form, Site};
use crm_kernel::culture::Labels;
use crm_kernel::deeds::{Asks, Deed, Done, Place as DeedPlace};
use crm_kernel::elements::{Detail, Element};
use crm_kernel::events::{BoxFuture, ObjectType};
use crm_kernel::records::Values;
use crm_kernel::screens::Screen;
use crm_kernel::structure::Block;
use crm_kernel::uses::{Setting, Usage};
use crm_kernel::{
    Code, Db, Migration, Module, OwnPage, Result, SettingsState, SettingsTable, TenantTx, Whole,
    WidgetDelivery,
};

use forms::FORMS;
use uuid::Uuid;

pub use component::{Accepted, Component, FormOf, Place, Reading, STANDARD, Sorted};
pub use reason::Reason;
pub use reports::REPORTS;

/// Kind of a widget among the settings that others use.
pub const WIDGET: &str = "widget";

pub use forms::FORM;

const WIDGETS: &str = "widgets.widgets";
const LAYOUTS: &str = "widgets.layouts";
const PAGES: &str = "widgets.pages";

pub struct Widgets {
    /// What widgets are made with, in the order shown to people.
    pub components: &'static [Component],
}

impl Module for Widgets {
    fn name(&self) -> &'static str {
        "widgets"
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &["schemas", "guards", "services"]
    }

    fn migrations(&self) -> &'static [Migration] {
        &[
            Migration {
                version: 1,
                sql: include_str!("../migrations/0001_widgets.sql"),
            },
            Migration {
                version: 2,
                sql: include_str!("../migrations/0002_pages.sql"),
            },
            Migration {
                version: 3,
                sql: include_str!("../migrations/0003_forms.sql"),
            },
            Migration {
                version: 4,
                sql: include_str!("../migrations/0004_page_kinds.sql"),
            },
            Migration {
                version: 5,
                sql: include_str!("../migrations/0005_lists_on_pages.sql"),
            },
            Migration {
                version: 6,
                sql: include_str!("../migrations/0006_section_names.sql"),
            },
            Migration {
                version: 7,
                sql: include_str!("../migrations/0007_rights_of_events.sql"),
            },
        ]
    }

    fn objects(&self) -> &'static [ObjectType] {
        &objects::OBJECTS
    }

    fn screens(&self) -> &'static [Screen] {
        &reports::SCREENS
    }

    fn settings(&self) -> &'static [SettingsTable] {
        const {
            &[
                SettingsTable::new(FORMS)
                    .in_modules(forms::in_modules)
                    .with_files("files", "forms"),
                SettingsTable::new(PAGES)
                    .in_modules(|all| crm_schemas::rows_told(all, PAGES, "module")),
                SettingsTable::new(WIDGETS)
                    .named_by(&["key"])
                    .also_in_modules(|all| crm_schemas::rows_in_modules(all, WIDGETS, "object")),
                SettingsTable::new(LAYOUTS)
                    .also_in_modules(|all| crm_schemas::rows_in_modules(all, LAYOUTS, "screen")),
            ]
        }
    }

    fn own_pages<'a>(
        &'a self,
        tx: &'a mut TenantTx,
    ) -> BoxFuture<'a, Result<Vec<&'static OwnPage>>> {
        Box::pin(pages::all(tx))
    }

    fn deeds<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        place: &'a DeedPlace,
    ) -> BoxFuture<'a, Result<Vec<Deed>>> {
        Box::pin(does::at(tx, self.components, place))
    }

    fn deed_asks<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        place: &'a DeedPlace,
        key: &'a str,
        _: &'a Values,
    ) -> BoxFuture<'a, Result<Option<Asks>>> {
        Box::pin(does::asks(tx, self.components, place, key))
    }

    fn act<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        place: &'a DeedPlace,
        key: &'a str,
        values: &'a Values,
    ) -> BoxFuture<'a, Result<Option<Done>>> {
        Box::pin(does::act(tx, self.components, place, key, values))
    }

    fn upgrade_settings(&self, state: &mut SettingsState) {
        pages::upgrade(state);
        layout::upgrade(state);
        store::upgrade(state);
    }

    fn take_away(&self, state: &mut SettingsState, whole: &Whole) {
        pages::take_away(state, whole);
    }

    fn put_aside(&self, state: &mut SettingsState, before: &SettingsState, whole: &Whole) {
        aside::put_aside(state, before, whole);
    }

    fn come_back<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let components = forms::with_standard(tx, self.components).await?;
            aside::come_back(tx, &components).await
        })
    }

    fn widgets<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        before: &'a SettingsState,
        after: &'a SettingsState,
    ) -> BoxFuture<'a, Result<Vec<WidgetDelivery>>> {
        Box::pin(delivered::widgets(tx, before, after))
    }

    fn unsound<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<Vec<Usage>>> {
        Box::pin(async move {
            let components = forms::with_standard(tx, self.components).await?;
            let mut unsound = store::unsound(tx, &components).await?;
            unsound.extend(layout::unsound(tx, &components).await?);
            Ok(unsound)
        })
    }

    fn check_settings(&self, settings: &SettingsState, _: &[Block]) -> Result<()> {
        forms::check_settings(settings)?;
        reach::check_settings(settings, &crm_schemas::needs_in(settings)?)?;
        pages::check(settings)
    }

    fn code(&self, settings: &SettingsState) -> Result<Vec<Code>> {
        forms::code(settings)
    }

    fn acts<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        object: &'a str,
    ) -> BoxFuture<'a, Result<Vec<(String, Labels)>>> {
        Box::pin(does::acts(tx, object))
    }

    fn uses<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        setting: &'a Setting<'a>,
    ) -> BoxFuture<'a, Result<Vec<Usage>>> {
        Box::pin(async move {
            let mut uses = store::relying_on(tx, setting).await?;
            uses.extend(layout::relying_on(tx, setting).await?);
            uses.extend(pages::relying_on(tx, setting).await?);
            uses.extend(forms::relying_on(tx, setting).await?);
            Ok(uses)
        })
    }

    fn elements<'a>(&'a self, tx: &'a mut TenantTx) -> BoxFuture<'a, Result<Vec<Element>>> {
        Box::pin(elements::all(tx))
    }

    fn inner_element<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        id: Uuid,
    ) -> BoxFuture<'a, Result<Option<Element>>> {
        Box::pin(part_building::element(tx, id))
    }

    fn element<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        element: &'a Element,
    ) -> BoxFuture<'a, Result<Option<Detail>>> {
        Box::pin(async move {
            if let Some(detail) = page_building::detail(tx, element).await? {
                return Ok(Some(detail));
            }
            if let Some(detail) = part_building::detail(tx, element).await? {
                return Ok(Some(detail));
            }
            if let Some(detail) = forms::building::detail(tx, element).await? {
                return Ok(Some(detail));
            }
            let components = forms::with_standard(tx, self.components).await?;
            widget_building::detail(tx, &components, element).await
        })
    }

    fn build_deeds<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        site: &'a Site,
    ) -> BoxFuture<'a, Result<Vec<Deed>>> {
        Box::pin(async move {
            let mut all = page_building::deeds(tx, site).await?;
            all.extend(widget_building::deeds(tx, site).await?);
            all.extend(forms::building::deeds(tx, site).await?);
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
            if let Some(form) = page_building::form(tx, site, key, given).await? {
                return Ok(Some(form));
            }
            if let Some(form) = forms::building::form(tx, site, (key, given)).await? {
                return Ok(Some(form));
            }
            let components = forms::with_standard(tx, self.components).await?;
            let asked = part_building::form(tx, &components, site, (key, given)).await?;
            if asked.is_some() {
                return Ok(asked);
            }
            widget_building::form(tx, &components, site, (key, given)).await
        })
    }

    fn build_confirmation<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        site: &'a Site,
        key: &'a str,
    ) -> BoxFuture<'a, Result<Option<Labels>>> {
        Box::pin(async move {
            if let Some(asked) = page_building::confirmation(tx, site, key).await? {
                return Ok(Some(asked));
            }
            if let Some(asked) = forms::building::confirmation(tx, site, key).await? {
                return Ok(Some(asked));
            }
            let components = forms::with_standard(tx, self.components).await?;
            let asked = part_building::confirmation(tx, &components, site, key).await?;
            if asked.is_some() {
                return Ok(asked);
            }
            widget_building::confirmation(tx, site, key).await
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
            if let Some(built) = page_building::build(tx, site, key, values).await? {
                return Ok(Some(built));
            }
            if let Some(built) = forms::building::build(tx, site, (key, values)).await? {
                return Ok(Some(built));
            }
            let components = forms::with_standard(tx, self.components).await?;
            let built = part_building::build(tx, &components, site, (key, values)).await?;
            if built.is_some() {
                return Ok(built);
            }
            widget_building::build(tx, &components, site, (key, values)).await
        })
    }

    fn routes(&self) -> Router<Db> {
        routes::routes(self.components)
    }
}
