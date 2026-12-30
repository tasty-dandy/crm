use serde::Serialize;
use ts_rs::TS;

/// Why this module refuses something, besides [`crm_kernel::Reason`] and
/// [`crm_schemas::Reason`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "PresetsReason")]
pub enum Reason {
    /// Another preset for the same object has this name.
    PresetExists {
        name: String,
    },
    /// Nothing that a preset can fill.
    UnknownPresetObject,
    /// What it has does not go in this field.
    UnsuitedPresetSource,
    UnknownPreset,
    /// Of a profile, for the same object.
    SeveralDefaultPresets,
}
