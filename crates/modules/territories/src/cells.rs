//! The cells of the globe, by H3. A place has a single cell worked out from where it is, the
//! smallest one; the larger ones are found by its code. They do not fit exactly in each
//! other: working each one out would put a place in cells that do not hold each other.

use h3o::{CellIndex, LatLng, Resolution};
use serde::Serialize;
use ts_rs::TS;

/// What a tenant can choose among.
pub const LEVELS: std::ops::RangeInclusive<i16> = 3..=9;

/// A cell that holds a place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "TerritoryCell")]
pub struct Cell {
    pub level: i16,
    /// As H3 writes it: "871fb4662ffffff".
    pub cell: String,
}

pub(crate) fn resolution(level: i16) -> Option<Resolution> {
    LEVELS
        .contains(&level)
        .then(|| Resolution::try_from(u8::try_from(level).ok()?).ok())
        .flatten()
}

/// The mean one, in square kilometres.
pub(crate) fn area(level: i16) -> f64 {
    resolution(level).map_or(0.0, Resolution::area_km2)
}

/// As the database keeps it: the first bit of a cell is never used.
pub(crate) fn stored(cell: CellIndex) -> i64 {
    i64::from_ne_bytes(u64::from(cell).to_ne_bytes())
}

pub(crate) fn read(stored: i64) -> Option<CellIndex> {
    CellIndex::try_from(u64::from_ne_bytes(stored.to_ne_bytes())).ok()
}

/// The cell of this level where this place is. `None` for what is not on the globe.
pub(crate) fn at(latitude: f64, longitude: f64, level: i16) -> Option<CellIndex> {
    let on_globe = (-90.0..=90.0).contains(&latitude) && (-180.0..=180.0).contains(&longitude);
    let place = on_globe.then(|| LatLng::new(latitude, longitude).ok())??;
    Some(place.to_cell(resolution(level)?))
}

/// The cells that hold this one, from the largest level to its own.
pub(crate) fn up(cell: CellIndex, largest: i16) -> Vec<Cell> {
    let smallest = i16::from(u8::from(cell.resolution()));
    (largest..=smallest)
        .filter_map(|level| {
            let cell = cell.parent(resolution(level)?)?.to_string();
            Some(Cell { level, cell })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NANTES: (f64, f64) = (47.2184, -1.5536);

    #[test]
    fn a_place_has_a_cell_at_each_level() {
        let smallest = at(NANTES.0, NANTES.1, 9).unwrap();
        let cells = up(smallest, 4);
        let levels: Vec<_> = cells.iter().map(|one| one.level).collect();
        assert_eq!(levels, [4, 5, 6, 7, 8, 9]);
        assert_eq!(cells[5].cell, smallest.to_string());
        assert_eq!(read(stored(smallest)), Some(smallest));
        assert!(stored(smallest) > 0);
    }

    /// Each level is found by the code of the smallest: what holds a cell always holds those
    /// inside it, wherever the place is.
    #[test]
    fn cells_hold_each_other() {
        let mut apart = 0;
        for step in 0..400 {
            let latitude = 43.0 + f64::from(step) * 0.017;
            let longitude = -1.0 + f64::from(step) * 0.013;
            let cells = up(at(latitude, longitude, 7).unwrap(), 5);
            let direct = at(latitude, longitude, 5).unwrap();
            apart += i32::from(cells[0].cell != direct.to_string());
            let inside: CellIndex = cells[2].cell.parse().unwrap();
            let parent = inside.parent(Resolution::Five).unwrap();
            assert_eq!(parent.to_string(), cells[0].cell);
        }
        // Otherwise, working out each level would do.
        assert!(apart > 0);
    }

    #[test]
    fn nothing_is_out_of_the_globe() {
        for (latitude, longitude) in [(91.0, 0.0), (0.0, 181.0), (f64::NAN, 0.0)] {
            assert_eq!(at(latitude, longitude, 9), None);
        }
        // The levels are not those of a place, but of the tenant.
        assert_eq!(at(NANTES.0, NANTES.1, 12), None);
    }
}
