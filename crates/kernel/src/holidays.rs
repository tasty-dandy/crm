//! Public holidays of the countries of the reference, computed by calendarium.

use std::sync::{Arc, LazyLock};

use axum::extract::State;
use calendarium::chrono::NaiveDate;
use calendarium::{Calendarium, DateKey, EventDate};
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
    /// In the languages that the package knows.
    names: Labels,
    /// Whether people do not work on that day.
    free: bool,
    /// Whether employers may choose not to give that day off.
    optional: bool,
    /// Codes of the only regions concerned. None: the whole country.
    regions: Vec<String>,
    /// What some regions do otherwise, for a holiday of the whole country.
    exceptions: Vec<RegionalRule>,
}

/// How some regions keep a holiday of the whole country.
#[derive(Debug, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct RegionalRule {
    observed: NaiveDate,
    free: bool,
    optional: bool,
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
    // Each region also has the holidays of the whole country, which come first.
    let mut national = Vec::new();
    for event in events(calendar, "", year)? {
        national.push(holiday(&event, Vec::new()));
    }
    let mut regional: Vec<Holiday> = Vec::new();
    for region in CALENDARS.regions(calendar) {
        for event in events(calendar, region, year)? {
            let same = |known: &&mut Holiday| known.date == event.date && known.name == event.name;
            let rule = (event.observed, event.free, event.optional);
            if let Some(known) = national.iter_mut().find(same) {
                if (known.observed, known.free, known.optional) != rule {
                    known.except(region, &event);
                }
            } else if let Some(known) = regional
                .iter_mut()
                .filter(same)
                .find(|known| (known.observed, known.free, known.optional) == rule)
            {
                known.regions.push(region.to_owned());
            } else {
                regional.push(holiday(&event, vec![region.to_owned()]));
            }
        }
    }
    let mut holidays = national;
    holidays.extend(regional);
    holidays.sort_by(|one, other| (one.date, &one.name).cmp(&(other.date, &other.name)));
    Ok(Holidays {
        holidays,
        unpublished: unpublished(calendar, year)?,
    })
}

fn events(calendar: &str, region: &str, year: i32) -> calendarium::Result<Vec<Arc<EventDate>>> {
    let dates = CALENDARS.get_dates(year, calendar, region, DateKey::Actual)?;
    Ok(dates.into_values().flat_map(|date| date.events).collect())
}

impl Holiday {
    fn except(&mut self, region: &str, event: &EventDate) {
        let known = self.exceptions.iter_mut().find(|rule| {
            (rule.observed, rule.free, rule.optional)
                == (event.observed, event.free, event.optional)
        });
        match known {
            Some(rule) => rule.regions.push(region.to_owned()),
            None => self.exceptions.push(RegionalRule {
                observed: event.observed,
                free: event.free,
                optional: event.optional,
                regions: vec![region.to_owned()],
            }),
        }
    }
}

fn holiday(event: &EventDate, regions: Vec<String>) -> Holiday {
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
        optional: event.optional,
        regions,
        exceptions: Vec::new(),
    }
}

/// The package leaves these holidays out. Several regions may have the same one.
fn unpublished(calendar: &str, year: i32) -> calendarium::Result<Vec<String>> {
    let mut names: Vec<String> = Vec::new();
    for period in CALENDARS.get_unpublished(year, calendar, None)? {
        if !names.contains(&period.name) {
            names.push(period.name);
        }
    }
    Ok(names)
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

    /// Days off in the whole country: mandatory, then optional.
    fn count(found: &Holidays) -> (usize, usize) {
        let national = found.holidays.iter().filter(|h| h.regions.is_empty());
        let (optional, mandatory): (Vec<_>, Vec<_>) =
            national.filter(|h| h.free).partition(|h| h.optional);
        (mandatory.len(), optional.len())
    }

    fn on<'a>(found: &'a Holidays, date: &str) -> &'a Holiday {
        let date: NaiveDate = date.parse().unwrap();
        found.holidays.iter().find(|h| h.date == date).unwrap()
    }

    #[test]
    fn optional_holidays_are_told_from_mandatory_ones() {
        let in_2026 = |calendar| compute(calendar, 2026).unwrap();
        assert_eq!(count(&in_2026("Macao_S_A_R")), (10, 10));
        assert_eq!(count(&in_2026("Germany")).1, 0);
        let brunei = in_2026("Brunei");
        assert_eq!(count(&brunei), (11, 4));
        let moved = on(&brunei, "2026-05-31");
        assert!(moved.optional);
        assert_eq!(moved.observed.to_string(), "2026-06-01");
    }

    #[test]
    fn a_region_keeps_its_own_rule() {
        let france = compute("France", 2026).unwrap();
        assert_eq!(count(&france), (1, 10));
        let easter_monday = on(&france, "2026-04-06");
        assert!(easter_monday.optional && easter_monday.regions.is_empty());
        let [rule] = &easter_monday.exceptions[..] else {
            panic!("{easter_monday:?}")
        };
        assert!(rule.free && !rule.optional);
        assert_eq!(rule.regions, ["57", "67", "68"]);
        assert!(on(&france, "2026-05-01").exceptions.is_empty());
        let good_friday = on(&france, "2026-04-03");
        assert_eq!(good_friday.regions, ["57", "67", "68"]);
        assert!(!good_friday.optional && good_friday.exceptions.is_empty());

        // Only the day off changes: Andalusia moves it to the Monday.
        let spain = compute("Spain", 2026).unwrap();
        let moved = &on(&spain, "2026-12-06").exceptions;
        assert!(
            moved
                .iter()
                .any(|rule| rule.observed.to_string() == "2026-12-07"),
            "{moved:?}"
        );
    }
}
