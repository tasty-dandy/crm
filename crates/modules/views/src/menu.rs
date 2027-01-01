//! The views: the lists that are in the menu, in its order.

use std::collections::HashSet;

use crm_kernel::culture::Labels;
use crm_kernel::records::RecordType;
use crm_kernel::{Context, Error, Result, TenantTx, views};
use crm_widgets::{REPORTS, reading};

use crate::contract::ViewSummary;
use crate::teller::{Teller, Words};
use crate::{modules, reason};

/// A list of the menu, for someone who sees it.
pub struct Listed {
    pub summary: ViewSummary,
    pub record: RecordType,
    pub shows: Shows,
}

/// Where its lines come from.
#[derive(Clone)]
pub enum Shows {
    /// All the records, with the columns that the tenant chose: see [`reading::RecordList`].
    List { columns: Option<Vec<String>> },
    /// Those of a report, by its key: see [`reading::Report`].
    Report { key: String },
}

/// An entry of the menu, for the order.
struct Entry {
    /// What others can be under, or come after.
    name: String,
    labels: Labels,
    under: Option<String>,
    follows: Option<String>,
    is_title: bool,
    is_seen: bool,
    lists: Vec<List>,
}

struct List {
    /// Name of the view.
    name: String,
    object: String,
    /// Its own, when it does not come from its page.
    label: Option<Labels>,
    shows: Shows,
}

pub async fn views(tx: &mut TenantTx, ctx: &Context, words: &Words) -> Result<Vec<Listed>> {
    let records = tx.records().await?;
    let record = |object: &str| records.iter().find(|one| one.object.name == object);
    let mut entries = Vec::new();
    for object in views::in_menu(tx) {
        let Some(record) = record(object) else {
            continue;
        };
        let target = record.object.properties.map(|one| one.target);
        entries.push(Entry {
            name: object.to_owned(),
            labels: record.table.names.into(),
            under: None,
            follows: None,
            is_title: false,
            is_seen: ctx.allows(record.table.read),
            lists: vec![List {
                name: target.unwrap_or(object).to_owned(),
                object: object.to_owned(),
                label: None,
                shows: Shows::List { columns: None },
            }],
        });
    }
    for page in reading::menu(tx, ctx).await? {
        let name = |list: &str| name_of(&page.module, &page.key, list);
        let lists = page.lists.into_iter().map(|list| List {
            name: name(&list.key),
            object: list.object,
            label: None,
            shows: Shows::List {
                columns: list.columns,
            },
        });
        entries.push(Entry {
            lists: lists.collect(),
            name: page.screen,
            labels: page.labels,
            under: page.under,
            follows: page.follows,
            is_title: page.is_title,
            is_seen: page.is_seen,
        });
    }
    let reports = reading::reports(tx, ctx).await?.into_iter();
    let reports = reports.map(|report| List {
        name: name_of_report(&report.key),
        object: report.object,
        label: Some(report.labels),
        shows: Shows::Report { key: report.key },
    });
    let mut listed = Vec::new();
    // Nothing goes under the reports, nor after them: they are the last of the menu.
    let mut all = branches(in_order(entries));
    all.push((None, all_reports(reports.collect())));
    for (group, entry) in all {
        let several = entry.lists.len() > 1;
        for list in entry.lists {
            let Some(record) = record(&list.object) else {
                continue;
            };
            let page = words.text(&entry.labels);
            let records = several.then(|| record.table.names.get(words.language));
            let (label, group) = match &list.label {
                // The page that it is on is above it.
                Some(own) => (words.text(own), Some(&entry.labels)),
                None => (label_of(&page, records), group.as_ref()),
            };
            listed.push(Listed {
                summary: ViewSummary {
                    name: list.name,
                    label,
                    group: group.map(|group| words.text(group)),
                    position: listed.len() + 1,
                },
                record: record.clone(),
                shows: list.shows,
            });
        }
    }
    Ok(listed)
}

fn all_reports(lists: Vec<List>) -> Entry {
    Entry {
        name: REPORTS.to_owned(),
        labels: reading::REPORTS_NAMES.into(),
        under: None,
        follows: None,
        is_title: false,
        is_seen: true,
        lists,
    }
}

/// Name of the view that a report is.
pub fn name_of_report(key: &str) -> String {
    format!("{REPORTS}.{key}")
}

/// Name of the view that a list on a page of the tenant is.
pub fn name_of(module: &str, page: &str, list: &str) -> String {
    format!("{module}.{page}.{list}")
}

/// What people call a list: its page, and what its records are if this one has several.
pub fn label_of(page: &str, records: Option<&str>) -> String {
    match records {
        Some(records) => format!("{page} – {records}"),
        None => page.to_owned(),
    }
}

/// One of the menu, or the list of an object that no entry leads to: those who make modules
/// see it on the screen too, from the diagram.
pub async fn find(
    tx: &mut TenantTx,
    ctx: &Context,
    words: &Words,
    views: Vec<Listed>,
    name: &str,
) -> Result<Listed> {
    let mut views = views.into_iter();
    if let Some(view) = views.find(|view| view.summary.name == name) {
        return Ok(view);
    }
    let records = tx.records().await?;
    let mut records = records.iter().filter(|_| modules::is_seen(ctx));
    let record = records.find(|one| name_in_settings(one) == name && ctx.allows(one.table.read));
    let record = record.ok_or_else(|| reason::unknown_view(name))?;
    Ok(Listed {
        summary: ViewSummary {
            name: name.to_owned(),
            label: record.table.names.get(words.language).to_owned(),
            group: None,
            position: 0,
        },
        record: record.clone(),
        shows: Shows::List { columns: None },
    })
}

fn name_in_settings(record: &RecordType) -> &str {
    let target = record.object.properties.as_ref().map(|one| one.target);
    target.unwrap_or(record.object.name)
}

/// Name of the view that has the records of this type, for [`find`].
pub async fn view_of(tx: &mut TenantTx, teller: &Teller, object: &str) -> Result<String> {
    if let Some(view) = teller.view_of(object) {
        return Ok(view);
    }
    let records = tx.records().await?;
    let record = records.iter().find(|one| one.object.name == object);
    Ok(name_in_settings(record.ok_or(Error::NotFound)?).to_owned())
}

/// Each entry that names another one comes just after it. The screens do the same: see
/// `web/src/core/menu.ts`.
fn in_order(entries: Vec<Entry>) -> Vec<Entry> {
    fn add(entries: &[Entry], i: usize, order: &mut Vec<usize>) {
        if order.contains(&i) {
            return;
        }
        order.push(i);
        for (next, entry) in entries.iter().enumerate() {
            if entry.follows.as_ref() == Some(&entries[i].name) {
                add(entries, next, order);
            }
        }
    }
    let known: HashSet<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
    let mut order = Vec::new();
    for (i, entry) in entries.iter().enumerate() {
        let follows = entry.follows.as_deref();
        if follows.is_none_or(|name| !known.contains(name)) {
            add(&entries, i, &mut order);
        }
    }
    // Those that only follow each other.
    for i in 0..entries.len() {
        add(&entries, i, &mut order);
    }
    let mut entries: Vec<_> = entries.into_iter().map(Some).collect();
    order
        .into_iter()
        .filter_map(|i| entries[i].take())
        .collect()
}

/// The entries that the person sees as they read them, each with the name of the one that
/// it is under. One whose entry above is not there is on the first level.
fn branches(entries: Vec<Entry>) -> Vec<(Option<Labels>, Entry)> {
    let mut entries = entries;
    entries.retain(|entry| entry.is_seen || entry.is_title);
    let first: HashSet<String> = entries
        .iter()
        .filter(|entry| entry.under.is_none())
        .map(|entry| entry.name.clone())
        .collect();
    let is_inside = |entry: &Entry| {
        let under = entry.under.as_ref();
        !entry.is_title && under.is_some_and(|under| first.contains(under))
    };
    let (inside, top): (Vec<_>, Vec<_>) = entries.into_iter().partition(is_inside);
    let mut inside: Vec<_> = inside.into_iter().map(Some).collect();
    let mut told = Vec::new();
    for entry in top {
        let (name, labels) = (entry.name.clone(), entry.labels.clone());
        let is_first = entry.under.is_none();
        told.push((None, entry));
        for one in inside.iter_mut().filter(|_| is_first) {
            if let Some(one) = one.take_if(|one| one.under.as_ref() == Some(&name)) {
                told.push((Some(labels.clone()), one));
            }
        }
    }
    told
}

#[cfg(test)]
mod tests {
    use crm_kernel::culture::Language;

    use super::*;

    fn entry(name: &str, follows: Option<&str>) -> Entry {
        Entry {
            name: name.to_owned(),
            labels: [(Language::En, name.to_owned())].into_iter().collect(),
            under: None,
            follows: follows.map(str::to_owned),
            is_title: false,
            is_seen: true,
            lists: Vec::new(),
        }
    }

    fn under(name: &str, above: &str, follows: Option<&str>) -> Entry {
        Entry {
            under: Some(above.to_owned()),
            ..entry(name, follows)
        }
    }

    fn ordered(entries: Vec<Entry>) -> String {
        let names = in_order(entries).into_iter().map(|entry| entry.name);
        names.collect::<Vec<_>>().join(" ")
    }

    /// « above/below » for one that is under another.
    fn told(entries: Vec<Entry>) -> String {
        let all = branches(in_order(entries)).into_iter();
        let names = all.map(|(group, entry)| match group {
            Some(group) => format!("{}/{}", group.get(Language::En).unwrap(), entry.name),
            None => entry.name,
        });
        names.collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn an_entry_comes_after_the_one_that_it_names() {
        let all = vec![
            entry("accounts", None),
            entry("contacts", None),
            entry("page", Some("accounts")),
        ];
        assert_eq!(ordered(all), "accounts page contacts");
        // What it named is gone.
        let all = vec![entry("a", None), entry("b", Some("gone")), entry("c", None)];
        assert_eq!(ordered(all), "a b c");
        let all = vec![
            entry("c", Some("b")),
            entry("a", None),
            entry("b", Some("a")),
            entry("d", Some("a")),
            entry("z", None),
        ];
        assert_eq!(ordered(all), "a b c d z");
        let circle = vec![
            entry("a", None),
            entry("b", Some("c")),
            entry("c", Some("b")),
        ];
        assert_eq!(ordered(circle), "a b c");
    }

    #[test]
    fn entries_go_under_another_one() {
        let all = vec![
            entry("accounts", None),
            under("b", "accounts", Some("a")),
            under("a", "accounts", None),
            entry("z", None),
        ];
        assert_eq!(told(all), "accounts accounts/a accounts/b z");
        let all = vec![entry("accounts", None), under("a", "gone", None)];
        assert_eq!(told(all), "accounts a");
        let all = vec![
            entry("accounts", None),
            under("a", "accounts", None),
            under("b", "a", None),
        ];
        assert_eq!(told(all), "accounts accounts/a b");
        let mut hidden = entry("accounts", None);
        hidden.is_seen = false;
        assert_eq!(told(vec![hidden, under("a", "accounts", None)]), "a");
    }
}
