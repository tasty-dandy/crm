use crm_kernel::culture::Labels;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Preset {
    pub id: Uuid,
    /// What it fills, by its name in the schemas: `accounts.addresses`. Never
    /// changes.
    pub target: String,
    #[sqlx(json)]
    pub labels: Labels,
    /// Values of the columns, by key.
    #[ts(as = "Map<String, Value>")]
    pub fields: Json<Map<String, Value>>,
    /// Those of the custom properties, by key.
    #[ts(as = "Map<String, Value>")]
    pub extended: Json<Map<String, Value>>,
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

/// A preset that the person can choose.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct AvailablePreset {
    /// Without the values that a record can no longer have.
    #[serde(flatten)]
    pub preset: Preset,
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
    pub fields: Map<String, Value>,
    #[serde(default)]
    pub extended: Map<String, Value>,
}

/// What may change once it exists.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct PresetUpdate {
    pub labels: Labels,
    #[serde(default)]
    pub fields: Map<String, Value>,
    #[serde(default)]
    pub extended: Map<String, Value>,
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
