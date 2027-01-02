//! The page « Rapports » that the program supplies. A report is a table of the tenant, with
//! its guard, its columns and its order, placed on this page like a widget on any other: it
//! has no settings of its own, and whoever may not arrange a screen cannot change one.

use crm_guards::Catalogue;
use crm_kernel::culture::{Labels, Names};
use crm_kernel::screens::Screen;
use crm_kernel::{Context, Error, Result, SettingsState, TenantTx};
use serde::Deserialize;

use crate::model::{Definition, Kept, Placed, Plug, Widget};
use crate::path::Path;
use crate::{LAYOUTS, Reason, WIDGETS, layout, offer};

/// Key of its screen.
pub const REPORTS: &str = "reports";

pub const NAMES: Names = Names::new("Rapports", "Reports", "Informes", "Berichte", "Report");

pub static SCREENS: [Screen; 1] = [Screen {
    key: REPORTS,
    names: NAMES,
    object: None,
}];

/// The component that a report is made with.
pub const TABLE: &str = "table";

/// Refuses on this page what is not a report, or would not always be there.
pub fn check(placed: &Placed, widget: &Widget) -> Result<()> {
    if widget.component != TABLE {
        return Err(Error::invalid(Reason::ReportIsTable).on("widget"));
    }
    match placed.hide_when_empty {
        true => Err(Error::invalid(Reason::UnsuitedSetting).on("hide_when_empty")),
        false => Ok(()),
    }
}

/// A report that someone sees.
pub struct Report {
    /// Among those of the page. It never changes.
    pub key: String,
    pub labels: Labels,
    /// Type of its records.
    pub object: String,
}

/// Those that the person sees, in the order of the page.
pub async fn seen(tx: &mut TenantTx, ctx: &Context) -> Result<Vec<Report>> {
    let Some(sections) = layout::saved(tx, REPORTS)
        .await?
        .and_then(|saved| saved.sections())
    else {
        return Ok(Vec::new());
    };
    let widgets = layout::widgets_of(tx, &sections).await?;
    if widgets.is_empty() {
        return Ok(Vec::new());
    }
    let catalogue = Catalogue::load(tx).await?;
    let reports = layout::placed(&sections).into_iter().filter_map(|placed| {
        let widget = widgets.get(&placed.widget)?;
        let path = Path::new(&catalogue, placed.from.as_deref()?, &placed.path).ok()?;
        path.is_seen(ctx).then(|| Report {
            key: placed.key.clone(),
            labels: widget.labels.clone(),
            object: widget.object.clone(),
        })
    });
    Ok(reports.collect())
}

/// A report in some settings.
pub struct ReportIn {
    pub key: String,
    pub labels: Labels,
    pub object: String,
    /// Keys of the information in its columns.
    pub columns: Vec<String>,
}

pub fn reports_in(state: &SettingsState) -> Vec<ReportIn> {
    let rows = |table: &str| state.get(table).map_or(&[][..], Vec::as_slice).iter();
    let saved = rows(LAYOUTS).find(|one| one["screen"] == REPORTS);
    let kept = saved.and_then(|one| Kept::deserialize(&one["definition"]).ok());
    let sections = kept.and_then(|kept| kept.whole().sections);
    let sections = sections.unwrap_or_default();
    let reports = layout::placed(&sections).into_iter().filter_map(|placed| {
        let widget = rows(WIDGETS).find(|one| one["key"] == placed.widget.as_str())?;
        let definition = Definition::deserialize(&widget["definition"]).ok()?;
        let plugs = definition.places.values().flatten();
        let columns = plugs.filter_map(|plug| match plug {
            Plug::Information { key } => Some(key.clone()),
            _ => None,
        });
        Some(ReportIn {
            key: placed.key.clone(),
            labels: Labels::deserialize(&widget["labels"]).unwrap_or_default(),
            object: widget["object"].as_str()?.to_owned(),
            columns: columns.collect(),
        })
    });
    reports.collect()
}

/// The names of some information of a type of record. One that is gone has none.
pub async fn names_of(
    tx: &mut TenantTx,
    object: &str,
    information: &[String],
) -> Result<Vec<Labels>> {
    let catalogue = Catalogue::load(tx).await?;
    let offers = offer::of(&catalogue, object);
    let names = information.iter().filter_map(|key| {
        let found = offers.iter().find(|offer| offer.key == *key);
        found.map(|offer| offer.labels.clone())
    });
    Ok(names.collect())
}
