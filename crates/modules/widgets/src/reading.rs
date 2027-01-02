//! The screens of a tenant for whoever reads them without drawing them: what is in the
//! menu, what the page of a record is made of, and what each widget shows. It is what the
//! screens get, and with the same rights.

use crm_guards::Kind as Read;
use crm_kernel::culture::{Labels, Names};
use crm_kernel::screens::ScreenType;
use crm_kernel::views::{self, Kind, Line, Lines, Table};
use crm_kernel::{Context, Error, Result, SettingsState, TenantTx};
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

pub use crate::check::LISTED;
use crate::component::Component;
pub use crate::data::Wanted;
use crate::data::{self, Data};
pub use crate::model::Sort;
pub use crate::model::{Block, RecordList};
use crate::model::{Kept, Section};
use crate::page::{self, ItemView, SectionView};
pub use crate::reports::{
    NAMES as REPORTS_NAMES, Report, ReportIn, names_of, reports_in, seen as reports,
};
use crate::{LAYOUTS, PAGES, REPORTS, STANDARD, check, forms, layout, pages};

/// A page in the menu, or a title that groups some.
pub struct Entry {
    /// Key of its screen.
    pub screen: String,
    pub module: String,
    pub key: String,
    pub labels: Labels,
    /// What it is under, and what it comes after: types of record, or screens of pages.
    pub under: Option<String>,
    pub follows: Option<String>,
    pub is_title: bool,
    /// Whether the person can open it.
    pub is_seen: bool,
    /// Its lists of records that the person sees, from top to bottom.
    pub lists: Vec<RecordList>,
}

/// Each entry of the menu that names another one comes just after it. The screens do the
/// same: see `web/src/core/menu.ts`.
pub fn in_order<T>(
    entries: Vec<T>,
    name: impl Fn(&T) -> &str,
    follows: impl Fn(&T) -> Option<&str>,
) -> Vec<T> {
    /// `after`: what each one comes after, by its place.
    fn add(after: &[Option<usize>], i: usize, order: &mut Vec<usize>) {
        if order.contains(&i) {
            return;
        }
        order.push(i);
        for (next, one) in after.iter().enumerate() {
            if *one == Some(i) {
                add(after, next, order);
            }
        }
    }
    let place = |asked: &str| entries.iter().position(|one| name(one) == asked);
    let after = entries.iter().map(|one| follows(one).and_then(place));
    let after: Vec<_> = after.collect();
    let mut order = Vec::new();
    for (i, one) in after.iter().enumerate() {
        if one.is_none() {
            add(&after, i, &mut order);
        }
    }
    // Those that only follow each other.
    for i in 0..after.len() {
        add(&after, i, &mut order);
    }
    let mut entries: Vec<_> = entries.into_iter().map(Some).collect();
    order
        .into_iter()
        .filter_map(|i| entries[i].take())
        .collect()
}

/// The pages that the tenant put in its menu, and those that only group others.
pub async fn menu(tx: &mut TenantTx, ctx: &Context) -> Result<Vec<Entry>> {
    let screens = tx.screens().await?;
    let records = tx.records().await?;
    let mut entries = Vec::new();
    for page in pages::find_all(tx).await? {
        let is_title = page.kind == pages::Kind::Title;
        if !page.in_menu && !is_title {
            continue;
        }
        let name = page.screen();
        let screen = screens.iter().find(|one| one.screen.key == name);
        let read = screen.and_then(|one| Some(one.page?.read));
        let is_seen = read.is_some_and(|read| ctx.allows(read));
        let mut lists = Vec::new();
        if let Some(screen) = screen.filter(|_| is_seen) {
            lists = lists_of(&layout::get(tx, screen).await?.sections);
        }
        lists.retain(|list| {
            let record = records.iter().find(|one| one.object.name == list.object);
            record.is_some_and(|record| ctx.allows(record.table.read))
        });
        entries.push(Entry {
            screen: name,
            module: page.module,
            key: page.key,
            labels: page.labels,
            under: page.under,
            follows: page.follows,
            is_title,
            is_seen,
            lists,
        });
    }
    Ok(entries)
}

/// A page that the tenant made, in some settings.
pub struct PageIn {
    /// Keys of its module and of the page, that never change.
    pub module: String,
    pub key: String,
    pub labels: Labels,
    pub in_menu: bool,
    /// Its lists of records, from top to bottom.
    pub lists: Vec<RecordList>,
}

pub fn pages_in(state: &SettingsState) -> Vec<PageIn> {
    let rows = |table: &str| state.get(table).map_or(&[][..], Vec::as_slice).iter();
    let pages = rows(PAGES).filter(|page| page["kind"] != json!(pages::Kind::Title));
    let pages = pages.map(|page| {
        let text = |key: &str| page[key].as_str().unwrap_or_default().to_owned();
        let screen = pages::screen_of(page);
        let layout = rows(LAYOUTS).find(|one| one["screen"].as_str() == Some(&screen));
        let kept = layout.and_then(|one| Kept::deserialize(&one["definition"]).ok());
        let sections = kept.and_then(|kept| kept.whole().sections);
        PageIn {
            module: text("module"),
            key: text("key"),
            labels: Labels::deserialize(&page["labels"]).unwrap_or_default(),
            in_menu: page["in_menu"] == json!(true),
            lists: lists_of(&sections.unwrap_or_default()),
        }
    });
    pages.collect()
}

fn lists_of(sections: &[Section]) -> Vec<RecordList> {
    let mut lists = Vec::new();
    check::each(sections, &mut |element, _| {
        if let check::Element::List(list) = element {
            lists.push(list.clone());
        }
    });
    lists
}

/// Something on the page of a record.
pub struct Shown {
    /// The names of the sections and of the tabs that contain it.
    pub within: Vec<Labels>,
    pub what: What,
}

pub enum What {
    Supplied(Block),
    /// It shows some records, or totals. What its component draws with them, when a tenant
    /// wrote it, is not known here.
    Widget {
        key: String,
        labels: Labels,
        /// Type of these records.
        object: String,
        /// It only does something when it is pressed.
        is_button: bool,
    },
}

/// What is on the page of a record for this person, from top to bottom, whatever the tab.
pub async fn page_of(
    tx: &mut TenantTx,
    ctx: &Context,
    standard: &'static [Component],
    screen: &ScreenType,
    record: Uuid,
) -> Result<Vec<Shown>> {
    let components = forms::with_standard(tx, standard).await?;
    let page = page::of(tx, ctx, &components, screen, Some(record), false).await?;
    let mut shown = Vec::new();
    collect(page.sections, &[], &components, &mut shown);
    Ok(shown)
}

fn collect(
    sections: Vec<SectionView>,
    within: &[Labels],
    components: &[Component],
    shown: &mut Vec<Shown>,
) {
    for section in sections {
        let mut names = within.to_vec();
        names.extend(section.labels);
        for item in section.content {
            let what = match item {
                ItemView::Section(inside) => {
                    collect(vec![inside], &names, components, shown);
                    continue;
                }
                ItemView::Supplied(block) => What::Supplied(block),
                ItemView::Widget(widget) => What::Widget {
                    is_button: check::find(components, &widget.component)
                        .is_ok_and(|one| one.reading == crate::Reading::Button),
                    key: widget.key,
                    labels: widget.labels,
                    object: widget.object,
                },
                // They tell nothing of the record.
                ItemView::Link(_) | ItemView::List(_) => continue,
            };
            shown.push(Shown {
                within: names.clone(),
                what,
            });
        }
        for tab in section.tabs {
            let mut names = names.clone();
            names.push(tab.labels);
            collect(tab.sections, &names, components, shown);
        }
    }
}

/// The components that show a record on each line, with its columns.
const LINES: [&str; 2] = ["list", "table"];

/// Name of a widget that shows records in lines, to whom it can be given in a file.
pub async fn listed(tx: &mut TenantTx, screen: &ScreenType, key: &str) -> Result<Labels> {
    let widget = page::widget_at(tx, screen, key).await?;
    match LINES.contains(&widget.component.as_str()) {
        true => Ok(widget.labels),
        false => Err(Error::NotFound),
    }
}

/// What a widget of the page of a record shows, as [`views::Table`]. `wanted`: some other
/// lines than those of the screen. `None` for a button.
pub async fn table(
    tx: &mut TenantTx,
    ctx: &Context,
    standard: &'static [Component],
    screen: &ScreenType,
    key: &str,
    record: Option<Uuid>,
    wanted: Wanted,
) -> Result<Option<Table>> {
    let components = forms::with_standard(tx, standard).await?;
    let data = page::data_from(tx, ctx, &components, screen, key, record, wanted).await?;
    Ok(table_of(data))
}

/// The same once it is read.
pub fn table_of(data: Data) -> Option<Table> {
    match data {
        Data::Rows {
            columns,
            rows,
            total,
            ..
        } => {
            let columns = named(columns, &rows);
            Some(Table {
                object: None,
                lines: lines(&columns, rows, total),
                columns,
            })
        }
        Data::Steps { steps } => Some(steps_table(steps)),
        Data::Button { .. } => None,
    }
}

fn lines(columns: &[views::Column], rows: Vec<data::Row>, total: i64) -> Lines {
    let lines = rows.into_iter().map(|row| Line {
        id: row.id,
        values: columns
            .iter()
            .map(|column| column.key.clone())
            .zip(row.values.0)
            .collect(),
    });
    Lines {
        lines: lines.collect(),
        total,
    }
}

/// A report for the programs: see [`crate::reports`].
pub struct ReportTable {
    /// Called after the information that each one tells: they keep their name when someone
    /// puts them in another order.
    pub columns: Vec<views::Column>,
    pub lines: Lines,
    /// What its records can be in the order of, the usual one first.
    pub sorts: Vec<(Sort, Labels)>,
}

pub async fn report(
    tx: &mut TenantTx,
    ctx: &Context,
    key: &str,
    wanted: Wanted,
) -> Result<ReportTable> {
    let screens = tx.screens().await?;
    let screen = layout::screen(&screens, REPORTS)?;
    let usual = page::widget_at(tx, screen, key).await?.definition.0.sort;
    let data = page::data_from(tx, ctx, &STANDARD, screen, key, None, wanted).await?;
    let Data::Rows {
        columns,
        rows,
        total,
        ..
    } = data
    else {
        return Err(Error::NotFound);
    };
    let mut sorts: Vec<(Sort, Labels)> = Vec::new();
    for column in &columns {
        let Some(information) = &column.sort else {
            continue;
        };
        for descending in [false, true] {
            let sort = Sort {
                information: information.clone(),
                descending,
            };
            if sorts.iter().all(|(known, _)| *known != sort) {
                sorts.push((sort, column.labels.clone().unwrap_or_default()));
            }
        }
    }
    if let Some(usual) = usual {
        let known = sorts.iter().position(|(sort, _)| *sort == usual);
        let first = match known {
            Some(at) => sorts.remove(at),
            None => {
                let information = std::slice::from_ref(&usual.information);
                let object = page::widget_at(tx, screen, key).await?.object;
                let names = names_of(tx, &object, information).await?;
                (usual, names.into_iter().next().unwrap_or_default())
            }
        };
        sorts.insert(0, first);
    }
    let columns: Vec<_> = columns
        .into_iter()
        .map(|mut column| {
            let several = column.information.is_some() && column.sort.is_none();
            if let Some(information) = &column.information {
                column.place.clone_from(information);
            }
            (column, several)
        })
        .collect();
    let (columns, several): (Vec<_>, Vec<_>) = columns.into_iter().unzip();
    let columns = named(columns, &[]).into_iter().zip(several);
    let columns: Vec<_> = columns
        .map(|(column, several)| if several { column.many() } else { column })
        .collect();
    Ok(ReportTable {
        lines: lines(&columns, rows, total),
        columns,
        sorts,
    })
}

/// The steps are lines too.
fn steps_table(steps: Vec<crate::rail::StepView>) -> Table {
    let step = Names::new("Étape", "Step", "Etapa", "Schritt", "Fase");
    let state = Names::new("État", "State", "Estado", "Zustand", "Stato");
    let lines = steps.into_iter().map(|step| {
        let named = json!({ "key": step.key, "labels": step.labels });
        let values = [
            ("step".to_owned(), named),
            ("state".to_owned(), json!(step.state)),
        ];
        Line {
            id: None,
            values: values.into_iter().collect(),
        }
    });
    let lines: Vec<Line> = lines.collect();
    Table {
        object: None,
        columns: vec![
            views::Column::new("step", step, Kind::Named),
            views::Column::new("state", state, Kind::Choice(crate::rail::STATES.into())),
        ],
        lines: Lines {
            total: i64::try_from(lines.len()).unwrap_or(i64::MAX),
            lines,
        },
    }
}

/// Each column is called after its place, with its rank there when it is not alone.
fn named(columns: Vec<data::Column>, rows: &[data::Row]) -> Vec<views::Column> {
    let mut places: Vec<String> = Vec::new();
    let columns = columns.into_iter().enumerate().map(|(i, column)| {
        let before = places.iter().filter(|place| **place == column.place);
        let key = match before.count() {
            0 => column.place.clone(),
            before => format!("{}_{}", column.place, before + 1),
        };
        places.push(column.place);
        let list = column.list.unwrap_or_default();
        let kind = match column.kind {
            Read::Text => Kind::Text,
            Read::Number => Kind::Number,
            Read::Duration => Kind::Duration,
            Read::Date => Kind::Date,
            Read::Boolean => Kind::Boolean,
            Read::Choice => Kind::Choice(column.of_choices),
            Read::Country => Kind::Country,
            Read::List | Read::Tree => Kind::List(list),
            Read::Person => Kind::Person,
            Read::Team => Kind::Team,
            Read::File => Kind::File,
            Read::Rows => Kind::Raw,
        };
        let labels = column
            .labels
            .unwrap_or_else(|| Labels::in_each(|_| key.clone()));
        let told = views::Column {
            about: column.about,
            added: column.added,
            ..views::Column::new(key, labels, kind)
        };
        match rows.iter().any(|row| row.values.0[i].is_array()) {
            true => told.many(),
            false => told,
        }
    });
    columns.collect()
}
