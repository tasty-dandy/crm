//! What a change of the settings takes from the views, for those who read them. What it
//! adds, moves or names otherwise takes nothing. The lists of the program never change.

use crm_kernel::culture::Labels;
use crm_kernel::{BrokenView, Error, Loss, Result, SettingsState, TenantTx, views};
use crm_schemas::{modules_in, object_in, present, properties_in};
use crm_widgets::reading::{LISTED, PageIn, RecordList, names_of, pages_in, reports_in};

use crate::listing::setting;
use crate::menu::{label_of, name_of, name_of_report};

/// `tx` is in a tenant that has the settings `before`.
pub async fn views(
    tx: &mut TenantTx,
    before: &SettingsState,
    after: &SettingsState,
) -> Result<Vec<BrokenView>> {
    let mut broken = of_reports(tx, before, after).await?;
    let pages: Vec<PageIn> = pages_in(before)
        .into_iter()
        .filter(|page| page.in_menu && !page.lists.is_empty())
        .collect();
    if pages.is_empty() {
        return Ok(broken);
    }
    let (before, after) = (present(before), present(after));
    let modules = modules_in(&before);
    let (now, kept) = (pages_in(&after), modules_in(&after));
    for page in &pages {
        let Some((_, module)) = modules.iter().find(|(key, _)| *key == page.module) else {
            continue;
        };
        let is_kept = kept.iter().any(|(key, _)| *key == page.module);
        let mut pages = now.iter();
        let same = pages.find(|one| one.module == page.module && one.key == page.key);
        // What is archived is still on its page, and shown to nobody.
        let lists = page.lists.iter();
        let lists: Vec<(&RecordList, Labels)> = lists
            .filter_map(|list| Some((list, object_in(&before, &list.object)?)))
            .collect();
        let several = lists.len() > 1;
        for (list, object) in lists {
            let losses = if !is_kept {
                let labels = module.clone();
                vec![Loss::Module { labels }]
            } else if object_in(&after, &list.object).is_none() {
                vec![Loss::Object { labels: object }]
            } else {
                match same {
                    None => vec![Loss::Page],
                    Some(page) if !page.in_menu => vec![Loss::Menu],
                    Some(page) => in_list(tx, list, page, &before, &after).await?,
                }
            };
            if !losses.is_empty() {
                broken.push(BrokenView {
                    name: name_of(&page.module, &page.key, &list.key),
                    labels: labels(tx, page, several.then_some(&list.object)).await?,
                    losses,
                });
            }
        }
    }
    Ok(broken)
}

/// The same for the reports, that are always in the menu.
async fn of_reports(
    tx: &mut TenantTx,
    before: &SettingsState,
    after: &SettingsState,
) -> Result<Vec<BrokenView>> {
    let reports = reports_in(before);
    if reports.is_empty() {
        return Ok(Vec::new());
    }
    let (before, after) = (present(before), present(after));
    let now = reports_in(&after);
    let mut broken = Vec::new();
    for report in reports_in(&before) {
        let same = now.iter().find(|one| one.key == report.key);
        let object = object_in(&before, &report.object);
        let losses = match (object, same) {
            (Some(labels), _) if object_in(&after, &report.object).is_none() => {
                vec![Loss::Object { labels }]
            }
            (_, Some(same)) if same.object == report.object => {
                let mut gone = report.columns;
                gone.retain(|key| !same.columns.contains(key));
                if gone.is_empty() {
                    continue;
                }
                let names = names_of(tx, &report.object, &gone).await?.into_iter();
                names.map(|labels| Loss::Column { labels }).collect()
            }
            _ => vec![Loss::List],
        };
        broken.push(BrokenView {
            name: name_of_report(&report.key),
            labels: report.labels,
            losses,
        });
    }
    Ok(broken)
}

/// What people call it, as [`crate::menu::views`] tells it.
async fn labels(tx: &mut TenantTx, page: &PageIn, object: Option<&String>) -> Result<Labels> {
    let Some(object) = object else {
        return Ok(page.labels.clone());
    };
    let records = tx.records().await?;
    let record = records.iter().find(|one| one.object.name == object);
    let names = record.map(|record| record.table.names);
    let each = page.labels.iter().map(|(language, name)| {
        let records = names.map(|names| names.get(language));
        (language, label_of(name, records))
    });
    Ok(each.collect())
}

/// What a list that is still on its page no longer has.
async fn in_list(
    tx: &mut TenantTx,
    list: &RecordList,
    page: &PageIn,
    before: &SettingsState,
    after: &SettingsState,
) -> Result<Vec<Loss>> {
    let mut lists = page.lists.iter();
    let same = lists.find(|one| one.key == list.key && one.object == list.object);
    let Some(same) = same else {
        return Ok(vec![Loss::List]);
    };
    let left = columns(after, same);
    let mut gone = columns(before, list);
    gone.retain(|key| !left.contains(key));
    if gone.is_empty() {
        return Ok(Vec::new());
    }
    let listing = match views::listing(tx, &list.object).await {
        Err(Error::NotFound) => return Ok(Vec::new()),
        listing => listing?,
    };
    // In the order of the list, with their names.
    let lost = gone.iter().filter_map(|key| {
        let mut columns = listing.columns.iter();
        let column = columns.find(|column| setting(column) == *key)?;
        let labels = column.labels.clone();
        Some(Loss::Column { labels })
    });
    Ok(lost.collect())
}

/// Keys of the columns that a list shows with these settings, after the name.
fn columns(state: &SettingsState, list: &RecordList) -> Vec<String> {
    let all = properties_in(state, &list.object).into_iter();
    let all: Vec<String> = all.chain(LISTED.map(str::to_owned)).collect();
    match &list.columns {
        None => all,
        Some(chosen) => {
            let chosen = chosen.iter().filter(|key| all.contains(key));
            chosen.cloned().collect()
        }
    }
}
