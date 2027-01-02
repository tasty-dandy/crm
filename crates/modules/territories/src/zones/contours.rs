//! Contours as a GeoJSON file has them, as the database keeps them, and the cells that they
//! have.

use std::collections::{BTreeMap, HashSet};
use std::fmt;

use crm_kernel::{Error, Result};
use geo::{Area, BoundingRect, Coord, LineString, MultiPolygon, Polygon, Simplify};
use h3o::CellIndex;
use h3o::geom::{ContainmentMode, TilerBuilder};
use serde::de::{IgnoredAny, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::value::RawValue;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use ts_rs::TS;

use crate::Reason;
use crate::cells::{area, resolution};

/// Different values of a property that are shown.
const SAMPLES: usize = 3;
/// A file tells its zones with a few properties, not with hundreds.
const MAX_COLUMNS: usize = 60;
/// Kept of a position: a centimetre.
const PRECISION: f64 = 1e7;
/// How far the outline seen from far can be from the true contour, in degrees.
const FAR: f64 = 0.004;

/// What a property is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ZonePropertyKind")]
pub enum Kind {
    Text,
    Number,
    Boolean,
}

/// A property that the file has.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, rename = "ZoneFileProperty")]
pub struct Found {
    /// Its name there.
    pub source: String,
    pub kind: Kind,
    /// Some of its values, as text.
    pub samples: Vec<String>,
    /// How many contours have it.
    pub filled: usize,
    /// No two contours have the same value.
    pub distinct: bool,
}

pub struct Feature {
    pub properties: Map<String, Value>,
    pub contour: MultiPolygon,
}

pub struct File {
    pub features: Vec<Feature>,
    pub found: Vec<Found>,
}

/// A longitude then a latitude. What follows, as the height, says nothing here.
struct Position(f64, f64);

impl<'de> Deserialize<'de> for Position {
    fn deserialize<D: Deserializer<'de>>(given: D) -> std::result::Result<Self, D::Error> {
        struct Read;
        impl<'de> Visitor<'de> for Read {
            type Value = Position;

            fn expecting(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
                to.write_str("a position")
            }

            fn visit_seq<A: SeqAccess<'de>>(
                self,
                mut all: A,
            ) -> std::result::Result<Position, A::Error> {
                let missing = || serde::de::Error::custom("a position has two numbers");
                let longitude = all.next_element()?.ok_or_else(missing)?;
                let latitude = all.next_element()?.ok_or_else(missing)?;
                while all.next_element::<IgnoredAny>()?.is_some() {}
                Ok(Position(longitude, latitude))
            }
        }
        given.deserialize_seq(Read)
    }
}

type Rings = Vec<Vec<Position>>;

#[derive(Deserialize)]
struct Root<'a> {
    #[serde(rename = "type")]
    kind: String,
    crs: Option<Value>,
    #[serde(borrow)]
    features: Option<Vec<&'a RawValue>>,
}

#[derive(Deserialize)]
struct ReadFeature<'a> {
    id: Option<Value>,
    properties: Option<Map<String, Value>>,
    #[serde(borrow)]
    geometry: Option<Geometry<'a>>,
}

#[derive(Deserialize)]
struct Geometry<'a> {
    #[serde(rename = "type")]
    kind: String,
    #[serde(borrow)]
    coordinates: Option<&'a RawValue>,
    #[serde(borrow, default)]
    geometries: Vec<Geometry<'a>>,
}

fn unreadable(error: &serde_json::Error) -> Error {
    Error::invalid(Reason::NotGeojson { line: error.line() }).on("file")
}

/// The coordinates of a file are longitudes and latitudes, unless it says something else.
fn check_system(crs: Option<&Value>) -> Result<()> {
    let Some(crs) = crs.filter(|crs| !crs.is_null()) else {
        return Ok(());
    };
    let name = crs["properties"]["name"].as_str().unwrap_or_default();
    // The last one is that of Europe, the same within a metre.
    let known = ["CRS84", "4326", "4979", "4258"];
    match known.iter().any(|one| name.ends_with(one)) {
        true => Ok(()),
        false => {
            let system = name.to_owned();
            Err(Error::invalid(Reason::OtherCoordinates { system }).on("file"))
        }
    }
}

fn polygon(rings: Rings) -> Result<Option<Polygon>> {
    let mut lines = Vec::new();
    for ring in rings {
        for Position(longitude, latitude) in &ring {
            if !(-180.0..=180.0).contains(longitude) || !(-90.0..=90.0).contains(latitude) {
                let system = String::new();
                return Err(Error::invalid(Reason::OtherCoordinates { system }).on("file"));
            }
        }
        let mut line: LineString = ring.into_iter().map(|one| (one.0, one.1)).collect();
        line.close();
        lines.push(line);
    }
    // A line that goes nowhere holds nothing.
    lines.retain(|line| line.0.len() >= 4);
    let mut lines = lines.into_iter();
    Ok(lines
        .next()
        .map(|outside| Polygon::new(outside, lines.collect())))
}

fn add(geometry: &Geometry<'_>, to: &mut Vec<Polygon>) -> Result<()> {
    let coordinates = geometry.coordinates.map_or("null", RawValue::get);
    let read = |error: serde_json::Error| unreadable(&error);
    match geometry.kind.as_str() {
        "Polygon" => {
            let rings: Option<Rings> = serde_json::from_str(coordinates).map_err(read)?;
            to.extend(rings.map(polygon).transpose()?.flatten());
        }
        "MultiPolygon" => {
            let all: Option<Vec<Rings>> = serde_json::from_str(coordinates).map_err(read)?;
            for rings in all.into_iter().flatten() {
                to.extend(polygon(rings)?);
            }
        }
        "GeometryCollection" => {
            for one in &geometry.geometries {
                add(one, to)?;
            }
        }
        // Points and lines hold nothing.
        _ => {}
    }
    Ok(())
}

fn feature(text: &str) -> Result<Feature> {
    let read: ReadFeature<'_> = serde_json::from_str(text).map_err(|error| unreadable(&error))?;
    let mut properties = read.properties.unwrap_or_default();
    if let Some(id) = read.id.filter(|id| !id.is_null()) {
        properties.entry("id").or_insert(id);
    }
    properties.retain(|_, value| !value.is_null());
    let mut polygons = Vec::new();
    if let Some(geometry) = &read.geometry {
        add(geometry, &mut polygons)?;
    }
    Ok(Feature {
        properties,
        contour: MultiPolygon(polygons),
    })
}

/// # Errors
///
/// When it is not GeoJSON, has no surface at all, or is not in longitudes and latitudes.
pub fn read(bytes: &[u8]) -> Result<File> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let text = std::str::from_utf8(bytes)
        .map_err(|_| Error::invalid(Reason::NotGeojson { line: 0 }).on("file"))?;
    let root: Root<'_> = serde_json::from_str(text).map_err(|error| unreadable(&error))?;
    check_system(root.crs.as_ref())?;
    let features = match (root.kind.as_str(), root.features) {
        ("FeatureCollection", Some(features)) => {
            let features = features.into_iter().map(|one| feature(one.get()));
            features.collect::<Result<Vec<_>>>()?
        }
        ("Feature", _) => vec![feature(text)?],
        _ => return Err(Error::invalid(Reason::NotGeojson { line: 0 }).on("file")),
    };
    if features.iter().all(|one| one.contour.0.is_empty()) {
        return Err(Error::invalid(Reason::NoContour).on("file"));
    }
    let found = found(&features);
    Ok(File { features, found })
}

/// As it is written on the screens. Nothing for what is not a single value.
pub fn told(value: &Value) -> Option<String> {
    let text = match value {
        Value::String(text) => text.trim().to_owned(),
        Value::Number(number) => number.to_string(),
        Value::Bool(yes) => yes.to_string(),
        _ => return None,
    };
    (!text.is_empty()).then_some(text)
}

fn found(features: &[Feature]) -> Vec<Found> {
    struct About<'a> {
        numbers: usize,
        booleans: usize,
        filled: usize,
        samples: Vec<String>,
        values: HashSet<String>,
        name: &'a str,
    }
    let mut ranks: BTreeMap<&str, usize> = BTreeMap::new();
    let mut all: Vec<About<'_>> = Vec::new();
    for feature in features {
        for (name, value) in &feature.properties {
            let Some(text) = told(value) else { continue };
            let rank = *ranks.entry(name).or_insert_with(|| {
                all.push(About {
                    numbers: 0,
                    booleans: 0,
                    filled: 0,
                    samples: Vec::new(),
                    values: HashSet::new(),
                    name,
                });
                all.len() - 1
            });
            let about = &mut all[rank];
            about.filled += 1;
            about.numbers += usize::from(value.is_number());
            about.booleans += usize::from(value.is_boolean());
            if about.samples.len() < SAMPLES && !about.samples.contains(&text) {
                about.samples.push(text.chars().take(80).collect());
            }
            about.values.insert(text);
        }
    }
    all.truncate(MAX_COLUMNS);
    let all = all.into_iter().map(|about| Found {
        source: about.name.to_owned(),
        kind: match about.filled {
            filled if filled == about.numbers => Kind::Number,
            filled if filled == about.booleans => Kind::Boolean,
            _ => Kind::Text,
        },
        distinct: about.values.len() == about.filled,
        samples: about.samples,
        filled: about.filled,
    });
    all.collect()
}

/// A value of the file, as what its column is. Nothing if it cannot be read so.
pub fn converted(value: &Value, kind: Kind) -> Option<Value> {
    let text = told(value)?;
    match kind {
        Kind::Text => Some(Value::String(text)),
        Kind::Number => {
            let plain: String = text.chars().filter(|one| !one.is_whitespace()).collect();
            let number: f64 = plain.replace(',', ".").parse().ok()?;
            match value {
                Value::Number(_) => Some(value.clone()),
                _ => serde_json::Number::from_f64(number).map(Value::Number),
            }
        }
        Kind::Boolean => match text.to_lowercase().as_str() {
            "true" | "1" | "yes" | "oui" | "sí" | "si" | "ja" | "sì" => Some(Value::Bool(true)),
            "false" | "0" | "no" | "non" | "nein" => Some(Value::Bool(false)),
            _ => None,
        },
    }
}

/// As the database keeps it: how many polygons, how many rings in each, how many points in
/// each, then the points.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a position is within 180 degrees, and a file within a few hundred megabytes"
)]
fn written(contour: &MultiPolygon) -> Vec<u8> {
    let mut bytes = Vec::new();
    let count = |bytes: &mut Vec<u8>, count: usize| {
        bytes.extend((count as u32).to_le_bytes());
    };
    count(&mut bytes, contour.0.len());
    for polygon in contour {
        count(&mut bytes, 1 + polygon.interiors().len());
        for ring in std::iter::once(polygon.exterior()).chain(polygon.interiors()) {
            count(&mut bytes, ring.0.len());
            for point in &ring.0 {
                bytes.extend(((point.x * PRECISION).round() as i32).to_le_bytes());
                bytes.extend(((point.y * PRECISION).round() as i32).to_le_bytes());
            }
        }
    }
    bytes
}

struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn four(&mut self) -> Option<[u8; 4]> {
        let (first, rest) = self.0.split_first_chunk::<4>()?;
        self.0 = rest;
        Some(*first)
    }

    fn count(&mut self) -> Option<u32> {
        self.four().map(u32::from_le_bytes)
    }

    fn degrees(&mut self) -> Option<f64> {
        let kept = self.four().map(i32::from_le_bytes)?;
        Some(f64::from(kept) / PRECISION)
    }

    fn contour(&mut self) -> Option<MultiPolygon> {
        let mut polygons = Vec::new();
        for _ in 0..self.count()? {
            let mut rings = Vec::new();
            for _ in 0..self.count()? {
                let mut ring = Vec::new();
                for _ in 0..self.count()? {
                    let x = self.degrees()?;
                    ring.push(Coord {
                        x,
                        y: self.degrees()?,
                    });
                }
                rings.push(LineString(ring));
            }
            let mut rings = rings.into_iter();
            polygons.push(Polygon::new(rings.next()?, rings.collect()));
        }
        Some(MultiPolygon(polygons))
    }
}

pub fn kept(bytes: &[u8]) -> Result<MultiPolygon> {
    let contour = Bytes(bytes).contour();
    contour.ok_or_else(|| Error::Internal("unread contour".to_owned()))
}

/// All that is kept of a contour.
pub struct Kept {
    pub contour: Vec<u8>,
    pub outline: Vec<u8>,
    /// Changes with it.
    pub mark: String,
    /// West, south, east, north.
    pub around: Option<[f64; 4]>,
    pub area: f64,
}

impl Kept {
    pub fn of(contour: &MultiPolygon) -> Self {
        let bytes = written(contour);
        let mark = Sha256::digest(&bytes);
        let around = contour.bounding_rect().map(|one| {
            let (least, most) = (one.min(), one.max());
            [least.x, least.y, most.x, most.y]
        });
        Self {
            outline: written(&simplified(contour, FAR)),
            mark: mark[..16].iter().map(|one| format!("{one:02x}")).collect(),
            area: surface(contour, around),
            contour: bytes,
            around,
        }
    }
}

/// Close enough to know how long it takes: degrees of longitude are as wide as in its middle.
fn surface(contour: &MultiPolygon, around: Option<[f64; 4]>) -> f64 {
    const DEGREE: f64 = 111.195;
    let Some([_, south, _, north]) = around else {
        return 0.0;
    };
    contour.unsigned_area() * DEGREE * DEGREE * f64::midpoint(south, north).to_radians().cos()
}

/// With fewer points, each one this close to the true line. A small one never vanishes.
pub fn simplified(contour: &MultiPolygon, within: f64) -> MultiPolygon {
    let simple = |polygon: &Polygon| {
        let less = polygon.simplify(within);
        match less.exterior().0.len() >= 4 {
            true => less,
            false => polygon.simplify(within / 20.0),
        }
    };
    MultiPolygon(contour.iter().map(simple).collect())
}

/// More cells than that are not worked out for a single contour: a country is enough.
const MOST: f64 = 6_000_000.0;

/// The cells of a contour, and how many of the smallest ones they are.
pub struct Tiled {
    /// None holds another, and seven that fill one are this one, up to the largest level.
    pub cells: Vec<CellIndex>,
    pub smallest: i64,
}

/// Each of the smallest cells is where its centre is. A contour as large as a continent is made
/// of larger ones.
pub fn tiled(contour: &MultiPolygon, surface: f64, largest: i16, smallest: i16) -> Result<Tiled> {
    let fine = (largest..=smallest).rev();
    let fine = fine.clone().find(|one| surface / area(*one) <= MOST);
    let fine = fine.unwrap_or(largest);
    let inside = 7_i64.pow(u32::try_from(smallest - fine).unwrap_or_default());
    let level = |level| {
        let found = resolution(level);
        found.ok_or_else(|| Error::Internal(format!("no level {level}")))
    };
    let mut tiler = TilerBuilder::new(level(fine)?)
        .containment_mode(ContainmentMode::ContainsCentroid)
        .build();
    let internal = |error: &dyn fmt::Display| Error::Internal(error.to_string());
    for polygon in contour {
        tiler
            .add(polygon.clone())
            .map_err(|error| internal(&error))?;
    }
    let mut cells: Vec<_> = tiler.into_coverage().collect();
    cells.sort_unstable();
    cells.dedup();
    let count = i64::try_from(cells.len()).unwrap_or(i64::MAX / inside) * inside;
    CellIndex::compact(&mut cells).map_err(|error| internal(&error))?;
    let largest = level(largest)?;
    let mut all = Vec::with_capacity(cells.len());
    for cell in cells {
        match cell.resolution() < largest {
            true => all.extend(cell.children(largest)),
            false => all.push(cell),
        }
    }
    Ok(Tiled {
        cells: all,
        smallest: count,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn square(west: f64, south: f64, side: f64) -> Value {
        let (east, north) = (west + side, south + side);
        json!([[
            [west, south],
            [east, south, 12.5],
            [east, north],
            [west, north],
            [west, south]
        ]])
    }

    fn collection(features: &Value) -> Vec<u8> {
        json!({ "type": "FeatureCollection", "features": features })
            .to_string()
            .into_bytes()
    }

    fn one(properties: &Value, coordinates: &Value) -> Value {
        json!({
            "type": "Feature",
            "properties": properties,
            "geometry": { "type": "Polygon", "coordinates": coordinates },
        })
    }

    fn reason(bytes: &[u8]) -> Value {
        let error = read(bytes).err().unwrap();
        error.told()["reason"].clone()
    }

    #[test]
    fn a_file_tells_what_its_properties_are() {
        let file = read(&collection(&json!([
            one(&json!({ "code": "44000", "people": 12, "town": "Nantes" }), &square(-1.6, 47.2, 0.1)),
            one(&json!({ "code": "44100", "people": 9.5, "town": "Nantes" }), &square(-1.5, 47.2, 0.1)),
            { "type": "Feature", "id": 7, "properties": null, "geometry": null },
        ])))
        .unwrap();
        assert_eq!(file.features.len(), 3);
        assert!(file.features[2].contour.0.is_empty());
        let found = |name: &str| file.found.iter().find(|one| one.source == name).unwrap();
        assert_eq!(found("code").kind, Kind::Text);
        assert!(found("code").distinct);
        assert_eq!(found("people").kind, Kind::Number);
        assert!(!found("town").distinct);
        assert_eq!(found("town").samples, ["Nantes"]);
        assert_eq!(found("id").filled, 1);
    }

    #[test]
    fn what_cannot_be_used_says_why() {
        assert_eq!(reason(b"PK\x03\x04"), "not_geojson");
        assert_eq!(reason(b"{\"type\": \"Topology\"}"), "not_geojson");
        assert_eq!(reason(b"\xff\xfe"), "not_geojson");
        let point = json!([{
            "type": "Feature", "properties": {},
            "geometry": { "type": "Point", "coordinates": [1.0, 2.0] },
        }]);
        assert_eq!(reason(&collection(&point)), "no_contour");
        // Those of France are in metres.
        let metres = json!([one(&json!({}), &square(355_000.0, 6_689_000.0, 100.0))]);
        assert_eq!(reason(&collection(&metres)), "other_coordinates");
        let mut named: Value = serde_json::from_slice(&collection(&json!([]))).unwrap();
        named["crs"] = json!({ "properties": { "name": "urn:ogc:def:crs:EPSG::2154" } });
        assert_eq!(reason(named.to_string().as_bytes()), "other_coordinates");
    }

    #[test]
    fn a_contour_is_kept_as_it_was() {
        let file = read(&collection(&json!([one(
            &json!({}),
            &square(-1.5, 47.0, 0.5)
        )])));
        let contour = &file.unwrap().features[0].contour;
        let bytes = Kept::of(contour);
        assert_eq!(kept(&bytes.contour).unwrap(), *contour);
        // Half a degree, there, is 55.6 by 37.7 kilometres.
        assert!((bytes.area - 2098.0).abs() < 5.0, "{}", bytes.area);
        assert!(kept(&bytes.contour[..20]).is_err());
    }

    #[test]
    fn neighbours_share_all_the_cells_between_them() {
        let tile = |west, side| {
            let file = read(&collection(&json!([one(
                &json!({}),
                &square(west, 47.0, side)
            )])));
            tiled(&file.unwrap().features[0].contour, 0.0, 4, 8).unwrap()
        };
        let (left, right, both) = (tile(-2.0, 0.5), tile(-1.5, 0.5), tile(-2.0, 1.0));
        // The last one is higher too.
        assert!(left.smallest + right.smallest < both.smallest);
        let all = |tiled: &Tiled| -> HashSet<CellIndex> {
            let small = tiled.cells.iter();
            small
                .flat_map(|cell| cell.children(h3o::Resolution::Eight))
                .collect()
        };
        let (left_cells, right_cells) = (all(&left), all(&right));
        assert_eq!(left_cells.len() as i64, left.smallest);
        assert!(left_cells.is_disjoint(&right_cells));
        assert!(left.cells.len() * 3 < left_cells.len());
        let none_larger = |one: &CellIndex| one.resolution() >= h3o::Resolution::Four;
        assert!(both.cells.iter().all(none_larger));
    }

    #[test]
    fn values_follow_what_their_column_is() {
        let number = |value: Value| converted(&value, Kind::Number);
        assert_eq!(number(json!("1 250,5")), Some(json!(1250.5)));
        assert_eq!(number(json!(12)), Some(json!(12)));
        assert_eq!(number(json!("about 3")), None);
        assert_eq!(converted(&json!(44000), Kind::Text), Some(json!("44000")));
        assert_eq!(converted(&json!("Oui"), Kind::Boolean), Some(json!(true)));
        assert_eq!(converted(&json!(["a"]), Kind::Text), None);
    }
}
