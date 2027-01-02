use serde::Serialize;
use ts_rs::TS;

/// Why this module refuses something, besides [`crm_kernel::Reason`].
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "TerritoriesReason")]
pub enum Reason {
    /// Only some levels can be chosen.
    LevelOutOfRange {
        least: i16,
        most: i16,
    },
    /// The smallest cells cannot be larger than the largest ones.
    LevelsReversed,
    /// A file of contours is GeoJSON. `line`: where it stops being read, or 0.
    NotGeojson {
        line: usize,
    },
    /// Nothing in the file has a surface.
    NoContour,
    /// Not in longitudes and latitudes. `system`: what the file says, or nothing.
    OtherCoordinates {
        system: String,
    },
    FileTooBig {
        megabytes: usize,
    },
    NoSpaceForZones,
    /// The file has no such property.
    PropertyMissing {
        name: String,
    },
    /// A zone needs something that tells it from the others.
    IdentifierMissing,
    /// Only one property can be the identifier, and only one the name.
    RoleTaken,
    /// Two properties of the same zones.
    PropertyNameTaken,
    ZoneSetNameTaken,
    /// Their cells are still being worked out.
    ZonesNotReady,
    /// All of them have a problem.
    NoZoneReady,
    /// Someone saved or replaced this file meanwhile.
    ZoneFileChanged,
}
