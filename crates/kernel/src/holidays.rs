//! Public holidays of the countries of the reference, computed by calendarium.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use axum::extract::State;
use calendarium::chrono::NaiveDate;
use calendarium::{Calendarium, DateKey, EventDate, gazetted_coverage};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::culture::{Labels, Language};
use crate::http::{Json, Path, Query};
use crate::{Db, Error, Reason, Result};

/// calendarium starts in 2020 for the holidays that governments publish year
/// by year.
const FIRST_YEAR: i32 = 2020;
const LAST_YEAR: i32 = 2050;

static CALENDARS: LazyLock<Calendarium> =
    LazyLock::new(|| Calendarium::bundled().expect("the calendars of the package are valid"));

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Holidays {
    /// In the order of the year.
    holidays: Vec<Holiday>,
    /// Holidays of the country whose date is not published yet for this year.
    unpublished: Vec<String>,
}

#[derive(Debug, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Holiday {
    date: NaiveDate,
    /// The day off, which may be moved when the date falls on a weekend.
    observed: NaiveDate,
    /// In English.
    name: String,
    /// In the languages that the package knows, often none.
    names: Labels,
    /// Whether people do not work on that day.
    free: bool,
    /// Codes of the only regions concerned. None: the whole country.
    regions: Vec<String>,
}

#[derive(Deserialize)]
pub(crate) struct Year {
    year: i32,
}

pub(crate) async fn of_country(
    State(db): State<Db>,
    Path(iso2): Path<String>,
    Query(Year { year }): Query<Year>,
) -> Result<Json<Holidays>> {
    if !(FIRST_YEAR..=LAST_YEAR).contains(&year) {
        return Err(Error::invalid(Reason::OutOfRange {
            min: FIRST_YEAR.into(),
            max: LAST_YEAR.into(),
        })
        .on("year"));
    }
    let calendar: Option<String> =
        sqlx::query_scalar("SELECT calendar FROM system.countries WHERE iso2 = $1")
            .bind(iso2)
            .fetch_optional(db.system())
            .await?
            .flatten();
    let calendar = calendar.ok_or(Error::NotFound)?;
    let holidays = compute(&calendar, year).map_err(|error| Error::Internal(error.to_string()))?;
    Ok(Json(holidays))
}

fn compute(calendar: &str, year: i32) -> calendarium::Result<Holidays> {
    // Each region also has the holidays of the whole country, which comes first.
    let mut found: BTreeMap<(NaiveDate, String), Holiday> = BTreeMap::new();
    for region in std::iter::once("").chain(CALENDARS.regions(calendar)) {
        let dates = CALENDARS.get_dates(year, calendar, region, DateKey::Actual)?;
        for event in dates.values().flat_map(|date| &date.events) {
            let key = (event.date, event.name.clone());
            if region.is_empty() {
                found.insert(key, holiday(event));
                continue;
            }
            let national = found
                .get(&key)
                .is_some_and(|known| known.regions.is_empty());
            if !national {
                let regional = found.entry(key).or_insert_with(|| holiday(event));
                regional.regions.push(region.to_owned());
            }
        }
    }
    Ok(Holidays {
        holidays: found.into_values().collect(),
        unpublished: unpublished(calendar, year),
    })
}

fn holiday(event: &EventDate) -> Holiday {
    let names = [
        (Language::Fr, "French"),
        (Language::En, "English"),
        (Language::Es, "Spanish"),
        (Language::De, "German"),
        (Language::It, "Italian"),
    ];
    Holiday {
        date: event.date,
        observed: event.observed,
        name: event.name.clone(),
        names: names
            .into_iter()
            .filter_map(|(language, name)| Some((language, event.translation(name)?.to_owned())))
            .collect(),
        free: event.free,
        regions: Vec::new(),
    }
}

/// The package leaves these holidays out without a word.
fn unpublished(calendar: &str, year: i32) -> Vec<String> {
    let late: Vec<String> = gazetted_coverage()
        .into_iter()
        .filter(|(_, (_, last))| year > *last)
        .map(|(function, _)| format!("[{function}]"))
        .collect();
    let configuration = CALENDARS.configuration(calendar);
    configuration
        .into_iter()
        .flat_map(|country| &country.periods)
        .filter(|period| late.iter().any(|rule| period.rule_date.contains(rule)))
        .map(|period| period.name.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_calendar_is_computed_over_all_the_years() {
        for calendar in CALENDARS.countries() {
            for year in FIRST_YEAR..=LAST_YEAR {
                let found = compute(calendar, year).unwrap();
                assert!(!found.holidays.is_empty(), "{calendar} {year}");
            }
        }
    }

    #[test]
    fn every_calendar_has_its_country() {
        let migration = include_str!("../migrations/system/0003_holidays.sql");
        for calendar in CALENDARS.countries() {
            assert!(
                migration.contains(&format!("', '{calendar}')")),
                "{calendar}"
            );
        }
    }

    #[test]
    fn dates_not_published_yet_are_told() {
        assert!(compute("Singapore", 2027).unwrap().unpublished.is_empty());
        assert_eq!(
            compute("Singapore", 2028).unwrap().unpublished,
            ["Deepavali"]
        );
        assert!(compute("France", 2050).unwrap().unpublished.is_empty());
    }
}
