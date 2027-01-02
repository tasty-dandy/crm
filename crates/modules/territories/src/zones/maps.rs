//! What a map draws of a file: its contours, and the cells that they became.

use std::collections::{BTreeMap, HashMap};

use crm_kernel::{Error, Reason as Usual, Result, TenantTx};
use geo::{MultiPolygon, Polygon, Rect, coord};
use h3o::Resolution;
use h3o::geom::{ContainmentMode, TilerBuilder};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use super::computing::{self, Computation};
use super::contours;
use crate::cells::{self, resolution};

/// More than that in sight says nothing any more.
const MOST_CELLS: f64 = 6_000.0;
const MOST_CONTOURS: i64 = 4_000;
/// Wider than that, in degrees, contours are drawn with fewer points.
const FROM_FAR: f64 = 1.5;

fn any_resolution(level: i16) -> Option<Resolution> {
    Resolution::try_from(u8::try_from(level).ok()?).ok()
}

/// What the map shows, in degrees.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Sight {
    west: f64,
    south: f64,
    east: f64,
    north: f64,
}

impl Sight {
    /// On the globe, and as wide as it at most.
    pub fn check(self) -> Result<Self> {
        let all = [self.west, self.south, self.east, self.north];
        if !all.iter().all(|one| one.is_finite()) || self.west >= self.east {
            let wide = Usual::OutOfRange {
                min: -180,
                max: 180,
            };
            return Err(Error::invalid(wide).on("west"));
        }
        let kept = Self {
            west: self.west.max(-180.0),
            south: self.south.max(-85.0),
            east: self.east.min(180.0),
            north: self.north.min(85.0),
        };
        if kept.south >= kept.north || kept.west >= kept.east {
            return Err(Error::invalid(Usual::OutOfRange { min: -85, max: 85 }).on("south"));
        }
        Ok(kept)
    }

    /// In square kilometres.
    fn surface(self) -> f64 {
        let width = (self.east - self.west).to_radians();
        let height = self.north.to_radians().sin() - self.south.to_radians().sin();
        6371.0 * 6371.0 * width * height
    }

    /// Of the smallest cells that are few enough. Seen from far, it can be one that the
    /// company does not work with.
    pub fn level(self, smallest: i16) -> i16 {
        let few = |level: &i16| {
            let mean = any_resolution(*level).map_or(f64::MAX, Resolution::area_km2);
            self.surface() / mean <= MOST_CELLS
        };
        (0..=smallest).rev().find(few).unwrap_or_default()
    }

    /// The cells of this level there.
    pub fn cells(self, level: i16) -> Result<Vec<h3o::CellIndex>> {
        let internal = |error: &dyn std::fmt::Display| Error::Internal(error.to_string());
        let resolution = any_resolution(level).ok_or_else(|| internal(&"no such level"))?;
        let mut all = Vec::new();
        // By parts: one that is half of the globe wide could be either half.
        let mut west = self.west;
        while west < self.east {
            let east = (west + 60.0).min(self.east);
            let mut tiler = TilerBuilder::new(resolution)
                .containment_mode(ContainmentMode::IntersectsBoundary)
                .build();
            let part = Rect::new(
                coord! { x: west, y: self.south },
                coord! { x: east, y: self.north },
            );
            let part: Polygon = part.to_polygon();
            tiler.add(part).map_err(|error| internal(&error))?;
            all.extend(tiler.into_coverage());
            west = east;
        }
        all.sort_unstable();
        all.dedup();
        Ok(all)
    }
}

/// The cells in sight, by what has them.
#[derive(Serialize, TS)]
#[ts(export, rename = "ZoneCells")]
pub struct Painted {
    /// Of the cells that are drawn. Larger than the smallest ones when seen from far: each is
    /// then where its centre is.
    level: i16,
    /// Of the smallest cells there are.
    smallest: i16,
    zones: Vec<PaintedZone>,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "ZoneCellsOfOne")]
struct PaintedZone {
    /// Of its contour in the file.
    number: i32,
    label: String,
    cells: Vec<String>,
}

/// `label`: what each contour is called, in SQL, from its `properties`.
pub async fn cells(
    tx: &mut TenantTx,
    file: Uuid,
    label: Option<&str>,
    sight: Sight,
) -> Result<Option<Painted>> {
    let Some(now) = computing::shown(tx, file).await? else {
        return Ok(None);
    };
    let Computation {
        id,
        largest,
        smallest,
        ..
    } = now;
    let level = sight.level(smallest);
    let seen = sight.cells(level)?;
    let finest = resolution(smallest).ok_or_else(|| Error::Internal("no level".to_owned()))?;
    // Each one with all those that hold its centre. Told one by one: a file that was just sent has
    // no statistics yet, and the database would otherwise read it whole for each cell.
    let (mut ranks, mut holders) = (Vec::new(), Vec::new());
    for (rank, cell) in (0_i32..).zip(&seen) {
        let centre = cell.center_child(finest).unwrap_or(*cell);
        for level in largest..=smallest {
            let holder = resolution(level).and_then(|level| centre.parent(level));
            ranks.push(rank);
            holders.push(holder.map_or(0, cells::stored));
        }
    }
    let found: Vec<(i32, i32)> = sqlx::query_as(
        "SELECT DISTINCT ON (seen.rank) seen.rank, held.number
         FROM unnest($2::int[], $3::bigint[]) seen (rank, cell)
              JOIN territories.zone_cells held ON held.computation = $1 AND held.cell = seen.cell
         ORDER BY seen.rank, territories.level(held.cell) DESC, held.number",
    )
    .bind(id)
    .bind(&ranks)
    .bind(&holders)
    .fetch_all(tx.conn())
    .await?;
    let mut of_each: BTreeMap<i32, Vec<String>> = BTreeMap::new();
    for (rank, number) in found {
        let rank = usize::try_from(rank).unwrap_or_default();
        of_each
            .entry(number)
            .or_default()
            .push(seen[rank].to_string());
    }
    let numbers: Vec<i32> = of_each.keys().copied().collect();
    let mut labels = labels(tx, file, label, &numbers).await?;
    let zones = of_each.into_iter().map(|(number, cells)| PaintedZone {
        label: labels.remove(&number).unwrap_or_default(),
        number,
        cells,
    });
    Ok(Some(Painted {
        level,
        smallest,
        zones: zones.collect(),
    }))
}

pub async fn labels(
    tx: &mut TenantTx,
    file: Uuid,
    label: Option<&str>,
    numbers: &[i32],
) -> Result<HashMap<i32, String>> {
    let Some(label) = label else {
        return Ok(HashMap::new());
    };
    let found: Vec<(i32, Option<String>)> = sqlx::query_as(
        "SELECT number, properties ->> $2 FROM territories.contours
         WHERE file_id = $1 AND number = ANY ($3)",
    )
    .bind(file)
    .bind(label)
    .bind(numbers)
    .fetch_all(tx.conn())
    .await?;
    let found = found.into_iter();
    Ok(found
        .filter_map(|(number, label)| Some((number, label?)))
        .collect())
}

/// Where these contours are: west, south, east, north.
pub async fn boxes(
    tx: &mut TenantTx,
    file: Uuid,
    numbers: &[i32],
) -> Result<HashMap<i32, [f64; 4]>> {
    let found: Vec<(i32, f64, f64, f64, f64)> = sqlx::query_as(
        "SELECT number, west, south, east, north FROM territories.contours
         WHERE file_id = $1 AND number = ANY ($2) AND west IS NOT NULL",
    )
    .bind(file)
    .bind(numbers)
    .fetch_all(tx.conn())
    .await?;
    let found = found.into_iter();
    Ok(found
        .map(|(number, west, south, east, north)| (number, [west, south, east, north]))
        .collect())
}

/// A contour as GeoJSON writes a MultiPolygon.
type Coordinates = Vec<Vec<Vec<[f64; 2]>>>;

#[derive(Serialize, TS)]
#[ts(export, rename = "ZoneContours")]
pub struct Drawn {
    zones: Vec<DrawnZone>,
    /// The smallest ones are left out: there are too many in sight.
    more: bool,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "ZoneContour")]
struct DrawnZone {
    number: i32,
    label: String,
    #[ts(type = "[number, number][][][]")]
    coordinates: Coordinates,
}

fn coordinates(contour: &MultiPolygon) -> Coordinates {
    let round = |degrees: f64| (degrees * 1e5).round() / 1e5;
    let polygons = contour.iter().map(|polygon| {
        let rings = std::iter::once(polygon.exterior()).chain(polygon.interiors());
        let rings = rings.map(|ring| ring.coords().map(|one| [round(one.x), round(one.y)]));
        rings.map(Iterator::collect).collect()
    });
    polygons.collect()
}

pub async fn contours(
    tx: &mut TenantTx,
    file: Uuid,
    label: Option<&str>,
    sight: Sight,
) -> Result<Drawn> {
    let from_far = sight.east - sight.west > FROM_FAR;
    let mut found: Vec<(i32, Vec<u8>, Option<String>)> = sqlx::query_as(
        "SELECT number, CASE WHEN $6 THEN outline ELSE contour END, properties ->> $7
         FROM territories.contours
         WHERE file_id = $1 AND west <= $4 AND east >= $2 AND south <= $5 AND north >= $3
         ORDER BY area DESC, number LIMIT $8",
    )
    .bind(file)
    .bind(sight.west)
    .bind(sight.south)
    .bind(sight.east)
    .bind(sight.north)
    .bind(from_far)
    .bind(label)
    .bind(MOST_CONTOURS + 1)
    .fetch_all(tx.conn())
    .await?;
    let most = usize::try_from(MOST_CONTOURS).unwrap_or_default();
    let more = found.len() > most;
    found.truncate(most);
    let within = (sight.east - sight.west) / 2_000.0;
    let drawn = tokio::task::spawn_blocking(move || {
        let zones = found.into_iter().map(|(number, contour, label)| {
            let contour = contours::simplified(&contours::kept(&contour)?, within);
            Ok(DrawnZone {
                number,
                label: label.unwrap_or_default(),
                coordinates: coordinates(&contour),
            })
        });
        zones.collect::<Result<Vec<_>>>()
    });
    let zones = drawn
        .await
        .map_err(|error| Error::Internal(error.to_string()))??;
    Ok(Drawn { zones, more })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRANCE: Sight = Sight {
        west: -5.0,
        south: 42.0,
        east: 8.0,
        north: 51.0,
    };

    #[test]
    fn what_is_in_sight_is_never_too_much() {
        let level = FRANCE.level(9);
        let cells = FRANCE.cells(level).unwrap();
        assert!(cells.len() > 500 && cells.len() < 8_000, "{}", cells.len());
        let close = Sight {
            west: -1.56,
            south: 47.2,
            east: -1.5,
            north: 47.24,
        };
        assert_eq!(close.level(9), 9);
        let world = Sight {
            west: -400.0,
            south: -90.0,
            east: 400.0,
            north: 90.0,
        };
        let world = world.check().unwrap();
        assert_eq!(world.level(9), 2);
        assert!(world.cells(2).unwrap().len() > 5_000);
    }

    #[test]
    fn a_map_looks_somewhere() {
        let wrong = Sight {
            west: 3.0,
            south: 1.0,
            east: 2.0,
            north: 2.0,
        };
        assert_eq!(wrong.check().unwrap_err().field(), Some("west"));
    }
}
