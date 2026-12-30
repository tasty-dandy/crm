use std::collections::BTreeMap;

use crm_kernel::culture::Labels;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

/// How a field is filled.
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
