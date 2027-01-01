//! What differs between the settings of two moments, in the words of those who
//! change them.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

use super::settings::{Settings, SettingsState, SettingsTable};
use crate::culture::{Labels, Names};
use crate::events::{
    Column, FieldChange, Linked, Links, Named, ObjectType, Part, Title, block_titles, title,
};
use crate::{Error, Result};

/// Column telling the place of a row among others.
const POSITION: &str = "position";
/// Columns that tell where a setting is found: what it is, and what has it.
const PLACE: [&str; 8] = [
    "id",
    "key",
    "module",
    "object",
    "object_id",
    "target",
    "screen",
    "list",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "SettingAction")]
pub enum Action {
    Added,
    Changed,
    Removed,
    /// Rows of the same table are in another order: a single change for all.
    Reordered,
}

/// A setting that differs.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "SettingChange")]
pub struct Change {
    pub action: Action,
    /// Type of the object, or of the one that it belongs to: `schema` for a
    /// property.
    pub object: &'static str,
    /// What it is.
    pub(crate) names: Names,
    /// Its name, as it is now if it still exists.
    pub(super) title: Option<Title>,
    /// Its name before, if it is not the same.
    pub(crate) old_title: Option<Title>,
    /// What it belongs to, with all its columns.
    #[ts(as = "Option<Value>")]
    pub(crate) owner: Option<Value>,
    /// What leads to it: its id, and the columns that name what has it. None
    /// once it is removed, or for an order.
    place: Option<BTreeMap<&'static str, String>>,
    /// Those that differ, or that say something for a new or a former setting.
    pub(crate) fields: Vec<FieldChange>,
    /// Id of its row. `Null` for an order, or for a table that has one row.
    #[serde(skip)]
    pub row: Value,
}

/// What a program is told of a [`Change`], with its names in every language.
pub struct Told {
    pub names: Names,
    pub title: Option<Labels>,
    pub old_title: Option<Labels>,
    /// What it belongs to.
    pub owner: Option<Labels>,
    /// Each field that differs, by its column: what it was, and what it is.
    pub fields: Value,
}

impl Change {
    pub fn told(&self) -> Told {
        let fields = self.fields.iter().map(|one| {
            let values = json!({ "before": one.before, "after": one.after });
            (one.key.clone(), values)
        });
        let owner = self.owner.as_ref().and_then(|owner| {
            let labels = Labels::deserialize(&owner["labels"]).ok();
            let named = ["name", "key", "target"];
            let named = named.iter().find_map(|column| owner[*column].as_str());
            labels.or_else(|| named.map(Labels::in_every_language))
        });
        Told {
            names: self.names,
            title: self.title.as_ref().map(Title::labels),
            old_title: self.old_title.as_ref().map(Title::labels),
            owner,
            fields: fields.collect::<serde_json::Map<_, _>>().into(),
        }
    }
}

/// What the rows of a table are.
#[derive(Clone, Copy)]
struct Kind {
    object: &'static ObjectType,
    /// When they only belong to such an object.
    part: Option<&'static Part>,
}

impl Kind {
    /// `row` is one of the table, if there is any.
    fn of(objects: &[&'static ObjectType], table: &str, row: Option<&Value>) -> Option<Self> {
        objects.iter().find_map(|&object| {
            if object.table == table && row.is_none_or(|row| object.has(row)) {
                return Some(Self { object, part: None });
            }
            let part = object.parts.iter().find(|part| part.table == table)?;
            Some(Self {
                object,
                part: Some(part),
            })
        })
    }

    fn names(self) -> Names {
        self.part.map_or(self.object.names, |part| part.names)
    }

    fn columns(self) -> Vec<&'static Column> {
        match self.part {
            Some(part) => part.columns.iter().collect(),
            // The rows of its parts are told by themselves.
            None => {
                let part = |key| self.object.parts.iter().any(|part| part.field == key);
                let columns = self.object.all_fields();
                columns.filter(|column| !part(column.key)).collect()
            }
        }
    }

    fn links(self) -> Links {
        self.part.map_or(self.object.links, |part| part.links)
    }

    fn title(self, row: &Value) -> Option<Title> {
        let columns = match self.part {
            // Theirs is the only one that has a name in several languages.
            Some(_) => &["labels"],
            None => self.object.title,
        };
        let values: Vec<_> = columns.iter().map(|&column| row[column].clone()).collect();
        title(&values)
    }
}

impl Settings {
    /// A table that no object tells of: its changes could not be shown.
    pub fn untold(&self) -> Option<&'static str> {
        let objects: Vec<_> = self.objects().collect();
        let tables = self.tables().filter(|table| !table.lists);
        let mut names = tables.map(SettingsTable::name);
        names.find(|name| Kind::of(&objects, name, None).is_none())
    }
}

pub fn describe(
    settings: &Settings,
    before: &SettingsState,
    after: &SettingsState,
) -> Result<Vec<Change>> {
    let objects: Vec<_> = settings.objects().collect();
    let blocks = settings.blocks();
    let titles = [before, after].map(|state| {
        let mut titles = titles(&objects, state);
        titles.extend(block_titles(&blocks));
        titles
    });
    let mut changes = Vec::new();
    // Told by what belongs to them, which comes after.
    let mut told_by_parts = Vec::new();
    for table in settings.tables() {
        let name = table.name();
        let (old, new) = (rows(before, name), rows(after, name));
        let mut moved: Vec<(Kind, Option<Value>)> = Vec::new();
        for (was, is) in pairs(old, new) {
            let Some(row) = is.or(was) else { continue };
            if was == is {
                continue;
            }
            let kind = Kind::of(&objects, name, Some(row))
                .ok_or_else(|| Error::Internal(format!("nothing tells what {name} is")))?;
            let owner = kind.part.and_then(|part| {
                let id = &row[part.owner];
                let owners = [after, before].map(|state| rows(state, kind.object.table));
                let mut owners = owners.into_iter().flatten();
                owners.find(|owner| owner["id"] == *id).cloned()
            });
            if let (Some(was), Some(is)) = (was, is)
                && only_moved(was, is)
            {
                let same =
                    |(known, of): &(Kind, _)| known.object.name == kind.object.name && *of == owner;
                if !moved.iter().any(same) {
                    moved.push((kind, owner));
                }
                continue;
            }
            let action = match (was, is) {
                (None, _) => Action::Added,
                (_, None) => Action::Removed,
                _ => Action::Changed,
            };
            // A mere link to something else, which has no name, says too little.
            let has_name = kind.columns().iter().any(|column| column.key == "labels");
            if let (Some(owner), Action::Added | Action::Removed) = (&owner, action)
                && has_name
            {
                told_by_parts.push((kind.object.table, action, owner["id"].clone()));
            }
            let fields = fields(kind, was, is, &titles);
            // Nothing that means something: a column that is new in the program.
            if action == Action::Changed && fields.is_empty() {
                continue;
            }
            let title = kind.title(row);
            let old_title = was.and_then(|was| kind.title(was));
            changes.push((
                name,
                Change {
                    action,
                    object: kind.object.name,
                    names: kind.names(),
                    old_title: old_title.filter(|old| Some(old) != title.as_ref()),
                    title,
                    owner,
                    place: is.map(place),
                    fields,
                    row: row["id"].clone(),
                },
            ));
        }
        changes.extend(moved.into_iter().map(|(kind, owner)| {
            let change = Change {
                action: Action::Reordered,
                object: kind.object.name,
                names: kind.names(),
                title: None,
                old_title: None,
                owner,
                place: None,
                fields: Vec::new(),
                row: Value::Null,
            };
            (name, change)
        }));
    }
    let changes = changes.into_iter().filter(|(table, change)| {
        !told_by_parts.iter().any(|(t, action, owner)| {
            t == table && *action == change.action && *owner == change.row
        })
    });
    Ok(changes.map(|(_, change)| change).collect())
}

fn rows<'a>(state: &'a SettingsState, table: &str) -> &'a [Value] {
    state.get(table).map_or(&[], Vec::as_slice)
}

type Pair<'a> = (Option<&'a Value>, Option<&'a Value>);

/// Each row as it was and as it is, those that went first. Without any id for a
/// table that always has one row.
fn pairs<'a>(old: &'a [Value], new: &'a [Value]) -> Vec<Pair<'a>> {
    let same = |rows: &'a [Value], row: &Value| rows.iter().find(|other| other["id"] == row["id"]);
    let gone = old.iter().filter(|row| same(new, row).is_none());
    gone.map(|row| (Some(row), None))
        .chain(new.iter().map(|row| (same(old, row), Some(row))))
        .collect()
}

fn place(row: &Value) -> BTreeMap<&'static str, String> {
    let known = PLACE.iter().filter_map(|&column| {
        let value = row[column].as_str()?;
        Some((column, value.to_owned()))
    });
    known.collect()
}

fn only_moved(was: &Value, is: &Value) -> bool {
    let (Some(was), Some(is)) = (was.as_object(), is.as_object()) else {
        return false;
    };
    is.iter()
        .all(|(key, value)| key == POSITION || was.get(key) == Some(value))
}

type Titles = HashMap<Named, Title>;

/// Names of all the objects, that others lead to by their id or their key.
fn titles(objects: &[&'static ObjectType], state: &SettingsState) -> Titles {
    let mut titles = Titles::new();
    for &object in objects {
        let kind = Kind { object, part: None };
        for row in rows(state, object.table)
            .iter()
            .filter(|row| object.has(row))
        {
            let Some(title) = kind.title(row) else {
                continue;
            };
            for value in ["id", "key"].iter().filter_map(|&key| row[key].as_str()) {
                titles.insert((object.name, value.to_owned()), title.clone());
            }
        }
    }
    titles
}

fn fields(
    kind: Kind,
    was: Option<&Value>,
    is: Option<&Value>,
    [old, new]: &[Titles; 2],
) -> Vec<FieldChange> {
    let mut fields = Vec::new();
    for column in kind.columns() {
        let value = |row: Option<&Value>| row.map_or(Value::Null, |row| row[column.key].clone());
        let (before, after) = (value(was), value(is));
        if before == after || column.key == POSITION {
            continue;
        }
        let title = |titles: &Titles, value: &Value| {
            Linked::of(kind.links(), column.key, value).title(titles)
        };
        fields.push(FieldChange {
            part: None,
            key: column.key.to_owned(),
            names: Some(column.names),
            extended: None,
            before_title: title(old, &before),
            after_title: title(new, &after),
            before,
            after,
        });
    }
    fields
}
