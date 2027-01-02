use std::collections::BTreeMap;

use crm_kernel::culture::Labels;
use crm_kernel::uses::Usage;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

/// How a field is filled, by a preset or by an action of a workflow. A preset only knows
/// the first two: see [`Reason::UnsuitedPresetSource`](crate::Reason).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export, rename = "PresetFill")]
pub enum Fill {
    /// Always with the same value.
    Constant { value: Value },
    /// With what a source has when the form opens.
    Copy {
        /// Key of a [`Source`](crate::source::Source).
        source: String,
    },
    /// With this record itself: the one that the source is.
    Link { source: String },
    /// With a day, counted from something that just happened.
    Date { days: u16, since: Since },
    /// The same, counted from the day that a source has.
    DaysAfter { days: u16, source: String },
    /// With a text that has holes.
    Text { text: Composed },
    /// With the text of the first case that the record is in.
    Cases {
        cases: Vec<Case>,
        /// When it is in none.
        #[serde(default)]
        otherwise: Composed,
    },
    /// With someone of a team.
    Team(Sharing),
}

/// How someone is chosen in a team.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "TeamSharing")]
pub struct Sharing {
    /// Id of the team.
    pub team: Uuid,
    pub way: Way,
    /// Key of the guard that a record meets to count. Without it, they all do.
    #[serde(default)]
    pub guard: Option<String>,
    /// Whoever has as many records that count is given no other one.
    #[serde(default)]
    pub most: Option<u32>,
    /// Who it is when nobody is free. Without anyone, the field has nobody.
    #[serde(default)]
    pub otherwise: Option<Uuid>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "SharingWay")]
pub enum Way {
    /// Whoever received one the longest ago.
    Turn,
    /// Whoever has the fewest records that count.
    Least,
}

/// A text with holes: what is typed, and the informations that take their place in it. A
/// hole is never looked for in a text: what people type means nothing else than itself.
pub type Composed = Vec<Part>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "TextPart")]
pub enum Part {
    /// As it was typed.
    Text(String),
    Hole(Hole),
}

/// An information, in the middle of a text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "TextHole")]
pub struct Hole {
    /// The same as for a [`Fill::Copy`].
    pub source: String,
    #[serde(default)]
    pub look: Look,
    /// Written instead when there is nothing. Without it, the hole goes away.
    #[serde(default)]
    pub otherwise: Option<String>,
}

/// How an information is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "TextLook")]
pub enum Look {
    #[default]
    AsIs,
    Uppercase,
    ShortDate,
    LongDate,
    /// With two decimals.
    Amount,
}

/// A text for the records that meet a guard.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "TextCase")]
pub struct Case {
    /// Its key.
    pub guard: String,
    #[serde(default)]
    pub text: Composed,
}

/// What the day of a [`Fill::Date`] is counted from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "FillSince")]
pub enum Since {
    /// The record entered the step.
    Entered,
    /// It left it.
    Left,
}

/// By key of the field.
pub type Fills = BTreeMap<String, Fill>;

#[derive(Clone, Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Preset {
    pub id: Uuid,
    /// What it fills, by its name in the schemas: `accounts.addresses`. Never
    /// changes.
    pub target: String,
    #[sqlx(json)]
    pub labels: Labels,
    /// The columns that it fills, by key.
    #[ts(as = "Fills")]
    pub fields: Json<Fills>,
    /// The same for the custom properties.
    #[ts(as = "Fills")]
    pub extended: Json<Fills>,
}

/// A preset for the screens of the settings.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct PresetDetail {
    #[serde(flatten)]
    pub preset: Preset,
    /// The profiles that have it.
    pub profiles: Vec<PresetProfile>,
    /// The imports that complete their records with it, among those that the person may know
    /// of. They wait for another choice once it is deleted.
    pub used_by: Vec<Usage>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct PresetProfile {
    pub profile_id: Uuid,
    pub is_default: bool,
}

/// A preset that the person can choose, with what it gives them: whatever the way
/// a field is filled, the forms receive its value.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct AvailablePreset {
    pub id: Uuid,
    pub target: String,
    pub labels: Labels,
    /// Values of the columns, by key, without those that a record can no longer
    /// have.
    pub fields: Map<String, Value>,
    /// The same for the custom properties.
    pub extended: Map<String, Value>,
    /// Applied without being asked for.
    pub is_default: bool,
}

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct PresetInput {
    pub target: String,
    pub labels: Labels,
    #[serde(default)]
    pub fields: Fills,
    #[serde(default)]
    pub extended: Fills,
}

/// What may change once it exists.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct PresetUpdate {
    pub labels: Labels,
    #[serde(default)]
    pub fields: Fills,
    #[serde(default)]
    pub extended: Fills,
}

/// A preset given to a profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct GivenPreset {
    pub preset_id: Uuid,
    /// Applied without being asked for. One at most for each target.
    pub is_default: bool,
}
