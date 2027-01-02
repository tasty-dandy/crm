//! Timezones, always by their IANA name: that of the tenant, and that of an address.

use chrono::{DateTime, Days, Duration, NaiveDateTime, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;

use crate::{Error, Reason, Result, TenantTx};

/// A type of record that is somewhere: one row of a table linked to it is its main
/// address. Its module tells it, so that nothing else has to know these tables.
#[derive(Clone, Copy, Debug)]
pub struct Located {
    /// Type of the record.
    pub object: &'static str,
    /// Full name of the table of the addresses.
    pub table: &'static str,
    /// Its columns: the record, the ISO2 code of the country, the postal code, and
    /// whether it is the main one.
    pub owner: &'static str,
    pub country: &'static str,
    pub postal_code: &'static str,
    pub is_main: &'static str,
    /// Its latitude and its longitude, in degrees, when it can have them.
    pub position: Option<(&'static str, &'static str)>,
}

/// The one of a name, or a refusal.
pub fn named(name: &str) -> Result<Tz> {
    name.parse()
        .map_err(|_| Error::invalid(Reason::UnknownTimezone))
}

/// That of the tenant.
pub async fn of_company(tx: &mut TenantTx) -> Result<Tz> {
    let name: String = sqlx::query_scalar("SELECT timezone FROM kernel.settings")
        .fetch_one(tx.conn())
        .await?;
    named(&name)
}

/// When the clocks of a place show this time. When they show it twice, the first one.
/// When they skip it, the first moment after it that exists.
pub fn moment(zone: Tz, local: NaiveDateTime) -> DateTime<Utc> {
    // No clock ever skipped more than a day.
    let skipped = (0..=24 * 60).map(Duration::minutes);
    let mut found = skipped.filter_map(|more| {
        let later = local.checked_add_signed(more)?;
        zone.from_local_datetime(&later).earliest()
    });
    found
        .next()
        .map_or_else(|| local.and_utc(), |found| found.with_timezone(&Utc))
}

/// The last time that it was this hour there.
pub fn last_due(now: DateTime<Utc>, zone: Tz, hour: i16) -> DateTime<Utc> {
    let hour = u32::try_from(hour).unwrap_or_default();
    let time = NaiveTime::from_hms_opt(hour, 0, 0).unwrap_or_default();
    let today = now.with_timezone(&zone).date_naive();
    let due = moment(zone, today.and_time(time));
    if due <= now {
        return due;
    }
    let yesterday = today.checked_sub_days(Days::new(1)).unwrap_or(today);
    moment(zone, yesterday.and_time(time))
}

/// Where an address in France is, overseas included. `None` in any other country: only
/// the addresses of France are known.
pub fn of_address(country: &str, postal_code: Option<&str>) -> Option<Tz> {
    let code: String = postal_code
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let territory = match country {
        "FR" => territory(&code),
        other => other,
    };
    Some(match territory {
        "FR" => Tz::Europe__Paris,
        "GP" => Tz::America__Guadeloupe,
        "MQ" => Tz::America__Martinique,
        "GF" => Tz::America__Cayenne,
        "RE" => Tz::Indian__Reunion,
        "PM" => Tz::America__Miquelon,
        "YT" => Tz::Indian__Mayotte,
        "BL" => Tz::America__St_Barthelemy,
        "MF" => Tz::America__Marigot,
        "TF" => Tz::Indian__Kerguelen,
        "WF" => Tz::Pacific__Wallis,
        "PF" => polynesia(&code),
        "NC" => Tz::Pacific__Noumea,
        _ => return None,
    })
}

/// ISO2 code of what a French postal code is in.
fn territory(code: &str) -> &'static str {
    match code {
        // Both kept their codes of Guadeloupe.
        "97133" => "BL",
        "97150" => "MF",
        _ => match code.get(..3) {
            Some("971") => "GP",
            Some("972") => "MQ",
            Some("973") => "GF",
            Some("974") => "RE",
            Some("975") => "PM",
            Some("976") => "YT",
            Some("977") => "BL",
            Some("978") => "MF",
            Some("984") => "TF",
            Some("986") => "WF",
            Some("987") => "PF",
            Some("988") => "NC",
            _ => "FR",
        },
    }
}

/// The Marquesas and the Gambier Islands do not have the time of Tahiti. Postal codes of
/// their communes: `communes.json` of @etalab/decoupage-administratif 6.1.0, from La Poste.
fn polynesia(code: &str) -> Tz {
    match code.parse() {
        Ok(98740..=98749 | 98796) => Tz::Pacific__Marquesas,
        Ok(98755 | 98792 | 98793) => Tz::Pacific__Gambier,
        _ => Tz::Pacific__Tahiti,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(zone: &str, local: &str) -> String {
        let moment = moment(named(zone).unwrap(), local.parse().unwrap());
        moment.format("%Y-%m-%dT%H:%M").to_string()
    }

    #[test]
    fn a_name_has_to_be_known() {
        assert_eq!(named("Europe/Paris").unwrap(), Tz::Europe__Paris);
        for unknown in ["", "Paris", "UTC+1", "Europe/Lyon", "europe/paris"] {
            assert!(named(unknown).is_err(), "{unknown}");
        }
    }

    #[test]
    fn a_time_is_the_one_that_the_clocks_show() {
        let at = |local| utc("Europe/Paris", local);
        assert_eq!(at("2027-01-15T08:00:00"), "2027-01-15T07:00");
        assert_eq!(at("2027-07-15T08:00:00"), "2027-07-15T06:00");
        // Both days when it changes.
        assert_eq!(at("2027-03-28T08:00:00"), "2027-03-28T06:00");
        assert_eq!(at("2027-10-31T08:00:00"), "2027-10-31T07:00");
        // Skipped: 2:00 is 3:00.
        for skipped in ["2027-03-28T02:00:00", "2027-03-28T02:30:00"] {
            assert_eq!(at(skipped), "2027-03-28T01:00", "{skipped}");
        }
        // Shown twice: the first one.
        assert_eq!(at("2027-10-31T02:30:00"), "2027-10-31T00:30");
        // A whole day that Samoa never had.
        assert_eq!(
            utc("Pacific/Apia", "2011-12-30T08:00:00"),
            "2011-12-30T10:00"
        );
    }

    #[test]
    fn an_address_in_france_tells_its_time() {
        let of = |country, code| of_address(country, code).map(Tz::name);
        for (country, code, zone) in [
            ("FR", Some("75002"), "Europe/Paris"),
            ("FR", Some("20200"), "Europe/Paris"),
            ("FR", None, "Europe/Paris"),
            ("FR", Some("97400"), "Indian/Reunion"),
            ("FR", Some("97 490"), "Indian/Reunion"),
            ("FR", Some("97110"), "America/Guadeloupe"),
            ("FR", Some("97133"), "America/St_Barthelemy"),
            ("FR", Some("97150"), "America/Marigot"),
            ("FR", Some("97200"), "America/Martinique"),
            ("FR", Some("97300"), "America/Cayenne"),
            ("FR", Some("97500"), "America/Miquelon"),
            ("FR", Some("97600"), "Indian/Mayotte"),
            ("FR", Some("98600"), "Pacific/Wallis"),
            ("FR", Some("98800"), "Pacific/Noumea"),
            ("FR", Some("98714"), "Pacific/Tahiti"),
            ("FR", Some("98742"), "Pacific/Marquesas"),
            ("FR", Some("98755"), "Pacific/Gambier"),
            ("RE", None, "Indian/Reunion"),
            ("GP", Some("97110"), "America/Guadeloupe"),
            ("MQ", None, "America/Martinique"),
            ("GF", None, "America/Cayenne"),
            ("YT", None, "Indian/Mayotte"),
            ("PM", None, "America/Miquelon"),
            ("BL", None, "America/St_Barthelemy"),
            ("MF", None, "America/Marigot"),
            ("NC", None, "Pacific/Noumea"),
            ("WF", None, "Pacific/Wallis"),
            ("TF", None, "Indian/Kerguelen"),
            ("PF", None, "Pacific/Tahiti"),
            ("PF", Some("98796"), "Pacific/Marquesas"),
            ("PF", Some("98793"), "Pacific/Gambier"),
        ] {
            assert_eq!(of(country, code), Some(zone), "{country} {code:?}");
        }
        for elsewhere in ["BE", "MC", "US", ""] {
            assert_eq!(of(elsewhere, Some("97400")), None, "{elsewhere}");
        }
    }

    #[test]
    fn the_night_is_that_of_the_place() {
        let zone: Tz = "Europe/Paris".parse().unwrap();
        let at = |text: &str| text.parse::<DateTime<Utc>>().unwrap();
        // Two o'clock there is one o'clock here in winter, midnight in summer.
        let due = |now: &str| last_due(at(now), zone, 2);
        assert_eq!(due("2027-01-02T00:59:00Z"), at("2027-01-01T01:00:00Z"));
        assert_eq!(due("2027-01-02T01:00:00Z"), at("2027-01-02T01:00:00Z"));
        assert_eq!(due("2027-07-02T12:00:00Z"), at("2027-07-02T00:00:00Z"));
        // That night, it is never two o'clock: three comes just after.
        assert_eq!(due("2027-03-28T12:00:00Z"), at("2027-03-28T01:00:00Z"));
    }
}
