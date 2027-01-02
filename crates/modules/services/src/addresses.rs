//! « Base Adresse Nationale »: the service of the CRM that puts an address as the post writes
//! it, checks that it exists and tells where it is (RNVP, in French). It asks a public service
//! of the State, or the one that the installation has instead.
//!
//! Only the address that someone types leaves: neither who lives there, nor who asks.

use axum::http::{Request, header};
use crm_kernel::Context;
use crm_kernel::culture::Names;
use crm_kernel::services::{Caller, ServiceFailure, Url};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::base::{Field, Kind};
use crate::model::{Found, NativeFiller};
use crate::native::CRM;

pub const KEY: &str = "find_address";
/// The table that it fills in, until a company chooses otherwise.
pub const TABLE: &str = "accounts.addresses";
/// The migration of this module that made it fill this table.
pub const SINCE: i64 = 6;
/// What it is given.
pub const TEXT: &str = "text";

pub const NAMES: Names = Names::new(
    "Base Adresse Nationale",
    "French national address database",
    "Base nacional de direcciones de Francia",
    "Nationale Adressdatenbank Frankreichs",
    "Base nazionale degli indirizzi francesi",
);

pub const INPUT: Names = Names::new("Adresse", "Address", "Dirección", "Adresse", "Indirizzo");

/// What it is for.
pub const CATEGORY: Names = Names::new(
    "Validation d'adresse (RNVP)",
    "Address validation",
    "Validación de direcciones",
    "Adressprüfung",
    "Convalida degli indirizzi",
);

/// Keys of what it gives.
pub const GIVES: [&str; 6] = [
    "line1",
    "postal_code",
    "city",
    "is_verified",
    "latitude",
    "longitude",
];

/// The countries that it knows. Its postal codes also lead overseas.
pub const COUNTRIES: [&str; 1] = ["FR"];

/// What it accepts, in characters.
const SHORTEST: usize = 3;
const LONGEST: usize = 200;
const RESULTS: &str = "5";
/// Below, a result only looks like what was typed.
const LEAST: f64 = 0.5;

pub fn name() -> String {
    format!("{CRM}:{KEY}")
}

/// How it fills its table at first, as a setting: the same as in the migration.
pub fn fill() -> Value {
    json!({
        "id": "d2aa54b4-d4a9-96c7-edaa-b49583e31fc1",
        "target": TABLE,
        "service": name(),
        "fields": GIVES.map(|key| json!({ "output": key, "field": key })),
    })
}

/// As whoever chooses what fills a table sees it.
pub fn filler() -> NativeFiller {
    NativeFiller {
        name: name(),
        labels: NAMES.into(),
        category: CATEGORY.into(),
        gives: GIVES.map(str::to_owned).to_vec(),
    }
}

pub fn fields() -> Vec<Field> {
    vec![Field::new(TEXT, INPUT, Kind::Text).required()]
}

/// As the service reads it, or nothing if it would refuse it.
fn asked(text: &str) -> Option<String> {
    let text = text.trim_start_matches(|sign: char| !sign.is_alphanumeric());
    let text: String = text.trim_end().chars().take(LONGEST).collect();
    (text.chars().count() >= SHORTEST).then_some(text)
}

/// What is found for this text, the closest first. Whoever asks has no transaction open.
pub async fn search(
    caller: &Caller,
    ctx: &Context,
    text: &str,
) -> std::result::Result<Vec<Found>, ServiceFailure> {
    let Some(text) = asked(text) else {
        return Ok(Vec::new());
    };
    let site = caller.address_finder();
    let site = site.ok_or(ServiceFailure::ServiceSilent)?.as_str();
    let site = site.trim_end_matches('/');
    let mut url =
        Url::parse(&format!("{site}/search")).map_err(|_| ServiceFailure::ServiceSilent)?;
    url.query_pairs_mut()
        .append_pair("q", &text)
        .append_pair("limit", RESULTS);
    let request = Request::get(url.as_str())
        .header(header::ACCEPT, "application/json")
        .body(Vec::new())
        .map_err(|_| ServiceFailure::ServiceSilent)?;
    let answer = match caller.call(ctx, request).await {
        // It makes nothing of this text.
        Err(ServiceFailure::ServiceRefuses { status: 400 }) => return Ok(Vec::new()),
        answer => answer.inspect_err(|failure| {
            tracing::warn!(?failure, "addresses cannot be found");
        })?,
    };
    read(&text, answer.body()).ok_or(ServiceFailure::ServiceUnreadable)
}

#[derive(Deserialize)]
struct Answer {
    features: Vec<Feature>,
}

#[derive(Deserialize)]
struct Feature {
    properties: Properties,
    geometry: Geometry,
}

#[derive(Deserialize)]
struct Properties {
    name: String,
    postcode: Option<String>,
    city: Option<String>,
    /// `housenumber`, `street`, `locality` or `municipality`.
    #[serde(rename = "type")]
    kind: String,
    score: f64,
}

#[derive(Deserialize)]
struct Geometry {
    /// The longitude first.
    coordinates: (f64, f64),
}

fn read(text: &str, answer: &[u8]) -> Option<Vec<Found>> {
    let answer: Answer = serde_json::from_slice(answer).ok()?;
    let number = number(text);
    let mut all: Vec<Found> = Vec::new();
    for Feature {
        properties,
        geometry,
    } in answer.features
    {
        let Properties {
            name,
            postcode,
            city,
            kind,
            score,
        } = properties;
        // A town alone is no address.
        let (Some(city), false) = (city, score < LEAST || kind == "municipality") else {
            continue;
        };
        // The street is there, and not the number that was typed: it stays, and so does
        // the doubt.
        let unknown = number.as_ref().filter(|_| kind != "housenumber");
        let line1 = match unknown {
            Some(number) => format!("{number} {name}"),
            None => name,
        };
        let mut one = Found::from([
            ("line1".to_owned(), line1),
            ("city".to_owned(), city),
            ("is_verified".to_owned(), unknown.is_none().to_string()),
        ]);
        one.extend(postcode.map(|code| ("postal_code".to_owned(), code)));
        if unknown.is_none() {
            let (longitude, latitude) = geometry.coordinates;
            one.insert("latitude".to_owned(), latitude.to_string());
            one.insert("longitude".to_owned(), longitude.to_string());
        }
        all.push(one);
    }
    // With the right number somewhere, another street without it is no help.
    if all.iter().any(|one| one["is_verified"] == "true") {
        all.retain(|one| one["is_verified"] == "true");
    }
    Some(all)
}

/// The number that an address starts with: « 12 », « 12 bis », « 12B ».
fn number(text: &str) -> Option<String> {
    let mut words = text.split([' ', ',']).filter(|word| !word.is_empty());
    let first = words
        .next()
        .filter(|word| word.starts_with(|c: char| c.is_ascii_digit()))?;
    let after = words
        .next()
        .filter(|word| ["bis", "ter", "quater"].contains(&word.to_lowercase().as_str()));
    Some(match after {
        Some(after) => format!("{first} {after}"),
        None => first.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feature(kind: &str, name: &str, score: f64) -> Value {
        json!({ "geometry": { "type": "Point", "coordinates": [2.33, 48.86] },
                "properties": { "type": kind, "name": name, "postcode": "75001",
                                "city": "Paris", "score": score, "label": "…" } })
    }

    fn told(text: &str, features: &[Value]) -> Vec<(String, String)> {
        let answer = json!({ "type": "FeatureCollection", "features": features });
        let found = read(text, answer.to_string().as_bytes()).unwrap();
        let told = |one: &Found| (one["line1"].clone(), one["is_verified"].clone());
        found.iter().map(told).collect()
    }

    fn one(line: &str, verified: bool) -> (String, String) {
        (line.to_owned(), verified.to_string())
    }

    #[test]
    fn an_address_comes_with_its_place() {
        let answer = json!({ "features": [feature("housenumber", "12 Rue de Rivoli", 0.9)] });
        let found = read("12 rue de rivoli", answer.to_string().as_bytes()).unwrap();
        assert_eq!(
            found,
            [Found::from(
                [
                    ("line1", "12 Rue de Rivoli"),
                    ("postal_code", "75001"),
                    ("city", "Paris"),
                    ("is_verified", "true"),
                    ("latitude", "48.86"),
                    ("longitude", "2.33"),
                ]
                .map(|(key, value)| (key.to_owned(), value.to_owned()))
            )]
        );
        assert!(read("12", b"<html>").is_none());
    }

    #[test]
    fn a_street_without_the_number_that_was_typed_stays_in_doubt() {
        let street = feature("street", "Rue de Rivoli", 0.7);
        let typed = "9999 bis, rue de rivoli";
        assert_eq!(
            told(typed, std::slice::from_ref(&street)),
            [one("9999 bis Rue de Rivoli", false)]
        );
        // Without a number, nothing is missing.
        assert_eq!(
            told("rue de rivoli", std::slice::from_ref(&street)),
            [one("Rue de Rivoli", true)]
        );
        let other = feature("housenumber", "12 Rue de Rivoli", 0.8);
        assert_eq!(
            told("12 rue de rivoli", &[street, other]),
            [one("12 Rue de Rivoli", true)]
        );
    }

    #[test]
    fn what_only_looks_like_it_is_left_out() {
        let all = [
            feature("housenumber", "12 Rue Violette", 0.48),
            feature("municipality", "Paris", 0.9),
        ];
        assert!(told("12 rue des licornes", &all).is_empty());
    }

    #[test]
    fn only_what_the_service_can_read_leaves() {
        assert_eq!(asked("  !!12 rue "), Some("12 rue".to_owned()));
        assert_eq!(asked("pa"), None);
        assert_eq!(asked("« »"), None);
        assert_eq!(asked(&"é".repeat(300)).unwrap().chars().count(), LONGEST);
    }
}
