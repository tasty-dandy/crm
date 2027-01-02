//! The settings, as they are kept and as the API has them.

use std::collections::BTreeMap;

use crate::button::Button;
use chrono::{DateTime, Utc};
use crm_kernel::culture::Labels;
use crm_kernel::deeds::{Deed, ScreenAction};
use crm_kernel::uses::Usage;
use crm_schemas::ToldAction;
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Widget {
    pub id: Uuid,
    /// What layouts use it by. Never changes.
    pub key: String,
    #[sqlx(json)]
    pub labels: Labels,
    pub component: String,
    /// Type of record that it shows.
    pub object: String,
    #[ts(as = "Definition")]
    pub definition: Json<Definition>,
    /// What it is now, to give back when it is saved with a screen.
    pub version: String,
}

/// A widget for the screens that change it.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct WidgetDetail {
    #[serde(flatten)]
    pub widget: Widget,
    pub used_by: Vec<Usage>,
    /// To set it, then to delete it.
    pub actions: [ToldAction; 2],
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct WidgetInput {
    /// Made from its name by default, when it is added.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub key: Option<String>,
    pub labels: Labels,
    pub component: String,
    pub object: String,
    pub definition: Definition,
}

/// A widget as someone is setting it, on the way from the record of a screen.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct WidgetDraft {
    pub component: String,
    pub object: String,
    pub definition: Definition,
    /// As for [`Placed`].
    #[ts(optional)]
    pub from: Option<String>,
    pub path: Vec<String>,
}

/// What a widget shows of its records.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields, default)]
#[ts(export, rename = "WidgetDefinition", optional_fields)]
pub struct Definition {
    /// Key of a guard: only the records that meet it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guard: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sort: Option<Sort>,
    /// Most records shown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// What goes in the places of the component, by key.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(as = "Option<BTreeMap<String, Vec<Plug>>>")]
    pub places: BTreeMap<String, Vec<Plug>>,
    /// A click opens the record.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>")]
    pub opens: bool,
    /// A button above its records makes one more.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adds: Option<Adds>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steps: Option<Steps>,
    /// What a click does, for a button.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub button: Option<Button>,
}

/// The button that makes a record of the type of the widget.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WidgetAdds")]
pub struct Adds {
    /// Its text: « Nouveau ticket ».
    pub labels: Labels,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WidgetSort")]
pub struct Sort {
    pub information: String,
    #[serde(default)]
    pub descending: bool,
}

impl Sort {
    /// As an address says it: a « - » puts the last ones first.
    pub fn read(text: &str) -> Self {
        let information = text.strip_prefix('-');
        Self {
            descending: information.is_some(),
            information: information.unwrap_or(text).to_owned(),
        }
    }
}

/// What is in a place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export, rename = "WidgetPlug")]
pub enum Plug {
    /// Of the record, by its key: a column or a property alike.
    Information { key: String },
    Calculation {
        calculation: Calculation,
        /// The number to add up. None to count the records.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        of: Option<String>,
    },
    /// The same words whatever the record.
    Text { labels: Labels },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "WidgetCalculation")]
pub enum Calculation {
    Count,
    Sum,
    Average,
}

/// Where the steps come from. A process will be another one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export, rename = "WidgetSteps")]
pub enum Steps {
    Guards {
        /// A step is only done once those before are.
        #[serde(default = "yes")]
        in_order: bool,
        steps: Vec<Step>,
    },
    /// The values of a choice, in their order.
    Choice { information: String },
}

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WidgetStep")]
pub struct Step {
    pub key: String,
    pub labels: Labels,
    /// Key of the one that tells that it is done.
    pub guard: String,
}

/// What is on a screen, from top to bottom.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Section {
    /// Among everything on the screen.
    pub key: String,
    /// Its name, above what is inside. None to show nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub labels: Option<Labels>,
    pub width: Width,
    pub arrangement: Arrangement,
    /// None of it when there are tabs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<Item>>")]
    pub content: Vec<Item>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<Tab>>")]
    pub tabs: Vec<Tab>,
}

/// Of what contains it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "SectionWidth")]
pub enum Width {
    Full,
    TwoThirds,
    Half,
    Third,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "SectionArrangement")]
pub enum Arrangement {
    /// Each keeps its size, and goes below when the line is full.
    Left,
    /// Each takes the width, below the previous one.
    Top,
    Tabs,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export, rename = "SectionItem")]
pub enum Item {
    Section(Section),
    Widget(Placed),
    Supplied(Block),
    Link(PageLink),
    List(RecordList),
}

/// What a module supplies, as the tenant set it on this screen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "SuppliedBlock")]
pub struct Block {
    pub key: String,
    #[serde(default)]
    pub size: Size,
    /// The title that it has by itself otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub labels: Option<Labels>,
    /// Key of the guard that the record of the screen must meet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub guard: Option<String>,
    /// Keys of the properties that it shows, in this order, when it shows some. All of
    /// them otherwise, even those that are added later.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub fields: Option<Vec<String>>,
}

/// All the records of a type, to search, to sort and to create. Only on a page: it
/// starts from no record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct RecordList {
    /// Among everything on the screen.
    pub key: String,
    /// Type of the records, that a tenant made.
    pub object: String,
    /// Keys of what each line tells after the name of the record, in this order: its
    /// properties, and some of [`crate::check::LISTED`]. All of it otherwise, even what
    /// is added later.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub columns: Option<Vec<String>>,
}

/// It opens another page, that the tenant made.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct PageLink {
    /// Among everything on the screen.
    pub key: String,
    /// Key of the screen of the page.
    pub page: String,
    /// The name of the page otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub labels: Option<Labels>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "WidgetSize")]
pub enum Size {
    #[default]
    Small,
    Medium,
    Large,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "SectionTab")]
pub struct Tab {
    /// It is in the address of the page.
    pub key: String,
    pub labels: Labels,
    /// Only shown when the record of the screen meets this guard. It arranges the
    /// screen, and protects nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub guard: Option<String>,
    #[serde(default)]
    pub sections: Vec<Section>,
}

/// A widget, put somewhere.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "PlacedWidget")]
pub struct Placed {
    /// Among everything on the screen: the same widget can be there twice.
    pub key: String,
    /// Key of the widget.
    pub widget: String,
    /// Type of record that the path starts from, on a screen without any record.
    /// That of the screen otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub from: Option<String>,
    /// Keys of the relations to follow.
    #[serde(default)]
    pub path: Vec<String>,
    #[serde(default)]
    pub size: Size,
    /// Only shown when the record of the screen meets this guard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub guard: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub hide_when_empty: bool,
    /// A button is only shown when a step of a workflow waits for its event, or when a
    /// workflow would start with it. One that no workflow listens to is always shown.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub awaited: bool,
    /// The roles that see it, if it is not for everyone. Never for a button: the right is that
    /// of its event.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<Uuid>>")]
    pub roles: Vec<Uuid>,
    /// Its button that makes one more record does nothing when the record of the screen does
    /// not meet this guard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub add_guard: Option<String>,
    /// What this button says then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub add_otherwise: Option<Labels>,
    /// The tab that a click on each step opens, by key of the step.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(optional, as = "Option<BTreeMap<String, String>>")]
    pub tabs: BTreeMap<String, String>,
}

/// The sections of a screen, as a tenant arranged them.
#[derive(Debug, Serialize, TS)]
pub struct Layout {
    /// What it is now, to give back when it is saved. None if nobody arranged it.
    pub version: Option<String>,
    /// The one that history and uses know. None if nobody arranged it.
    pub id: Option<Uuid>,
    /// Those of the program otherwise.
    pub sections: Vec<Section>,
    /// Keys of what the modules supply and people do not want there. The rest is
    /// shown at the end when nobody placed it.
    pub removed: Vec<String>,
}

/// The same for those who arrange it.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ScreenLayout")]
pub struct LayoutView {
    #[serde(flatten)]
    #[ts(flatten)]
    pub layout: Layout,
    /// To arrange it. None for a page of the tenant.
    #[ts(as = "Option<ScreenAction>")]
    pub customize: Option<Deed>,
    /// To have it as it comes again. None if it is.
    #[ts(as = "Option<ScreenAction>")]
    pub reset: Option<Deed>,
    /// The last time that it was arranged. None if nobody did, or if it came with
    /// what the tenant was made from.
    pub changed: Option<LastChange>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct LastChange {
    pub at: DateTime<Utc>,
    /// Name of the person, when it was one.
    pub by: Option<String>,
}

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ScreenLayoutInput")]
pub struct LayoutInput {
    /// The one that was read.
    pub version: Option<String>,
    pub sections: Vec<Section>,
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub removed: Vec<String>,
    /// Added or changed at the same time: all of it is saved, or nothing.
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<WidgetChange>>")]
    pub widgets: Vec<WidgetChange>,
}

#[derive(Debug, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum WidgetChange {
    /// The sections name it by its key. It gets another one if someone else took it
    /// meanwhile.
    New { widget: WidgetInput },
    Changed {
        id: Uuid,
        /// The one that was read.
        version: String,
        widget: WidgetInput,
    },
}

/// The settings of a screen, as they are kept. Those where nothing was removed are
/// only the sections.
#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Kept {
    Sections(Vec<Section>),
    Whole(Whole),
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Whole {
    /// None: the screen is as it comes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sections: Option<Vec<Section>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removed: Vec<String>,
    /// What waits there for something archived to come back.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aside: Vec<Aside>,
}

/// What left a screen when what it shows was archived.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Aside {
    pub item: Item,
    /// None for what a module supplies and people had removed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spot: Option<Spot>,
}

/// Where something was, by the keys of what was around: it is found again though
/// the screen changed meanwhile.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spot {
    pub section: String,
    /// What came before it in this section, in order, then after.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub before: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub after: Vec<String>,
}

impl Item {
    /// Among everything on the screen.
    pub fn key(&self) -> &str {
        match self {
            Self::Section(section) => &section.key,
            Self::Widget(placed) => &placed.key,
            Self::Supplied(block) => &block.key,
            Self::Link(link) => &link.key,
            Self::List(list) => &list.key,
        }
    }
}

impl Kept {
    pub fn whole(self) -> Whole {
        match self {
            Self::Sections(sections) => Whole {
                sections: Some(sections),
                ..Whole::default()
            },
            Self::Whole(whole) => whole,
        }
    }
}

impl From<Whole> for Kept {
    fn from(whole: Whole) -> Self {
        match whole {
            Whole {
                sections: Some(sections),
                removed,
                aside,
            } if removed.is_empty() && aside.is_empty() => Self::Sections(sections),
            whole => Self::Whole(whole),
        }
    }
}

impl Definition {
    /// The event that it sends, as the schemas name it.
    pub fn event(&self) -> Option<&str> {
        self.button.as_ref().map(|button| button.event.as_str())
    }
}
