//! What a rule is, and when it has an event leave.

use std::collections::BTreeMap;

use chrono::{DateTime, Days, Months, NaiveDate, NaiveDateTime, NaiveTime, Utc};
use chrono_tz::Tz;
use crm_kernel::culture::Labels;
use crm_kernel::timezone::moment;
use crm_kernel::{Error, Reason as Common, Result};
use crm_presets::Fill;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::Reason;

/// Longest delay, in any unit.
const MAX_AMOUNT: i32 = 3650;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[ts(export, rename = "DateRuleUnit")]
pub enum Unit {
    Day,
    Week,
    Month,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[ts(export, rename = "DateRuleSide")]
pub enum Side {
    Before,
    After,
}

/// For a date typed when it is already too late.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[ts(export, rename = "DateRulePast")]
pub enum WhenPast {
    Nothing,
    /// The event leaves at once.
    Send,
}

/// By key of the field of the event. Only constants, and copies of what the record has:
/// `record.extended.amount`, or of what it leads to: `record.parent.fields.name`.
pub type Fills = BTreeMap<String, Fill>;

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct Rule {
    pub id: Uuid,
    pub module: String,
    pub event: String,
    pub object: String,
    pub field: String,
    #[sqlx(json)]
    pub labels: Labels,
    pub amount: i32,
    pub unit: Unit,
    pub side: Side,
    pub at: String,
    pub timezone_of: Option<String>,
    pub timezone_link: Option<String>,
    pub guard: Option<String>,
    pub when_past: WhenPast,
    #[sqlx(json)]
    pub values: Fills,
    pub version: i32,
}

/// Whose main address tells the time zone: a record that has one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "DateRulePlace")]
pub struct Place {
    /// Its type: `account`.
    pub object: String,
    /// What leads there from the record: `extended.customer`. None if it is the record.
    pub link: Option<String>,
}

/// All that a tenant sets of a rule.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct DateRuleInput {
    /// Type of the records.
    pub object: String,
    /// Key of their date, among their information.
    pub field: String,
    pub amount: i32,
    pub unit: Unit,
    pub side: Side,
    /// `08:00`.
    pub at: String,
    /// None for the time zone of the tenant.
    pub timezone: Option<Place>,
    /// Key of a guard.
    pub guard: Option<String>,
    pub when_past: WhenPast,
    #[ts(as = "BTreeMap<String, Fill>")]
    pub values: Fills,
}

impl DateRuleInput {
    /// What no rule can have, whatever the settings.
    pub fn wrongs(&self) -> Vec<Error> {
        let mut all = Vec::new();
        if !(0..=MAX_AMOUNT).contains(&self.amount) {
            let (min, max) = (0, MAX_AMOUNT.into());
            all.push(Error::invalid(Common::OutOfRange { min, max }).on("amount"));
        }
        if time(&self.at).is_none() {
            all.push(Error::invalid(Reason::InvalidTime).on("at"));
        }
        all
    }

    /// Refuses it.
    pub fn validated(self) -> Result<Self> {
        match self.wrongs().into_iter().next() {
            Some(error) => Err(error),
            None => Ok(self),
        }
    }
}

/// Two digits for each: the only way that it is written.
fn time(at: &str) -> Option<NaiveTime> {
    let time = NaiveTime::parse_from_str(at, "%H:%M").ok()?;
    (time.format("%H:%M").to_string() == at).then_some(time)
}

/// When something leaves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Leaving {
    /// The date of the record.
    pub day: NaiveDate,
    /// What the clocks are meant to show.
    pub local: NaiveDateTime,
    pub zone: Tz,
    pub due_at: DateTime<Utc>,
}

impl Rule {
    pub fn place(&self) -> Option<Place> {
        let object = self.timezone_of.clone()?;
        let link = self.timezone_link.clone();
        Some(Place { object, link })
    }

    /// As someone would type it.
    pub fn into_input(self) -> DateRuleInput {
        DateRuleInput {
            timezone: self.place(),
            object: self.object,
            field: self.field,
            amount: self.amount,
            unit: self.unit,
            side: self.side,
            at: self.at,
            guard: self.guard,
            when_past: self.when_past,
            values: self.values,
        }
    }

    /// `None` for a date too far away to be one.
    pub fn leaving(&self, day: NaiveDate, zone: Tz) -> Option<Leaving> {
        let amount = u32::try_from(self.amount).ok()?;
        let before = self.side == Side::Before;
        let days = |days: u32| {
            let days = Days::new(days.into());
            match before {
                true => day.checked_sub_days(days),
                false => day.checked_add_days(days),
            }
        };
        let leaves = match (self.unit, before) {
            (Unit::Day, _) => days(amount),
            (Unit::Week, _) => days(amount * 7),
            // The last day of a shorter month.
            (Unit::Month, true) => day.checked_sub_months(Months::new(amount)),
            (Unit::Month, false) => day.checked_add_months(Months::new(amount)),
        }?;
        let local = leaves.and_time(time(&self.at)?);
        Some(Leaving {
            day,
            local,
            zone,
            due_at: moment(zone, local),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, sqlx::Type, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[ts(export, rename = "DepartureState")]
pub enum State {
    Planned,
    Past,
    Sent,
    Unmet,
    Refused,
}

/// What was worked out last for a record.
#[derive(Clone, Copy, Debug)]
pub struct Known {
    pub state: State,
    pub day: NaiveDate,
    pub local: NaiveDateTime,
    pub due_at: DateTime<Utc>,
}

/// What a record has now.
#[derive(Clone, Copy, Debug)]
pub enum Found {
    Leaving(Leaving),
    /// No date.
    Nothing,
    /// Archived.
    Away,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// As it was.
    Keep,
    Forget,
    /// Leaves then.
    Plan,
    /// Too late, but asked for.
    SendNow,
    TooLate,
}

/// What becomes of a departure. `typed`: someone just gave this date to the record.
///
/// - Whatever left, or did not when it was due, is over: the same date never has it leave
///   again. Another one does, if there is still time.
/// - What was planned and only waits is never lost, nor is it too late: another time zone
///   only moves it.
/// - « At once » is for a date being typed: neither a new rule nor a copy of the CRM sends
///   anything about all the dates of the past.
pub fn outcome(
    rule: &Rule,
    known: Option<Known>,
    found: Found,
    typed: bool,
    now: DateTime<Utc>,
) -> Outcome {
    let leaving = match (found, known) {
        (Found::Leaving(leaving), _) => leaving,
        (_, None) => return Outcome::Keep,
        (Found::Away, Some(known)) => {
            return match known.state {
                State::Planned => Outcome::Forget,
                _ => Outcome::Keep,
            };
        }
        (Found::Nothing, Some(known)) => {
            return match known.state {
                State::Planned | State::Past => Outcome::Forget,
                _ => Outcome::Keep,
            };
        }
    };
    let in_time = leaving.due_at > now;
    let late = match typed && rule.when_past == WhenPast::Send {
        true => Outcome::SendNow,
        false => Outcome::TooLate,
    };
    let anew = if in_time { Outcome::Plan } else { late };
    let Some(known) = known else {
        return anew;
    };
    let same = known.local == leaving.local && known.day == leaving.day;
    match known.state {
        State::Planned if same && known.due_at == leaving.due_at => Outcome::Keep,
        State::Planned if same => Outcome::Plan,
        State::Planned => anew,
        State::Past if same && !in_time => Outcome::Keep,
        State::Past => anew,
        _ if same => Outcome::Keep,
        _ if known.day == leaving.day && !in_time => Outcome::Keep,
        _ => anew,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(amount: i32, unit: Unit, side: Side, at: &str) -> Rule {
        Rule {
            id: Uuid::nil(),
            module: "contracts".to_owned(),
            event: "to_renew".to_owned(),
            object: "m_contracts:contract".to_owned(),
            field: "extended.ends_on".to_owned(),
            labels: Labels::default(),
            amount,
            unit,
            side,
            at: at.to_owned(),
            timezone_of: None,
            timezone_link: None,
            guard: None,
            when_past: WhenPast::Nothing,
            values: Fills::new(),
            version: 1,
        }
    }

    fn leaving(rule: &Rule, day: &str, zone: &str) -> Leaving {
        let zone = zone.parse().unwrap();
        rule.leaving(day.parse().unwrap(), zone).unwrap()
    }

    #[test]
    fn a_delay_is_counted_in_days_weeks_or_months() {
        use Side::{After, Before};
        use Unit::{Day, Month, Week};
        for (amount, unit, side, day, expected) in [
            (30, Day, Before, "2027-03-31", "2027-03-01T08:00:00"),
            (0, Day, Before, "2027-03-31", "2027-03-31T08:00:00"),
            (2, Week, After, "2027-12-25", "2028-01-08T08:00:00"),
            (1, Month, Before, "2027-03-31", "2027-02-28T08:00:00"),
            (1, Month, After, "2028-01-31", "2028-02-29T08:00:00"),
        ] {
            let found = leaving(&rule(amount, unit, side, "08:00"), day, "Europe/Paris");
            assert_eq!(found.local, expected.parse().unwrap(), "{amount} {unit:?}");
        }
        let far = rule(3650, Month, After, "08:00");
        let last = NaiveDate::MAX;
        assert!(far.leaving(last, Tz::Europe__Paris).is_none());
    }

    #[test]
    fn it_leaves_at_the_time_that_the_clocks_show() {
        let at_eight = rule(0, Unit::Day, Side::Before, "08:00");
        let utc = |rule: &Rule, day, zone| leaving(rule, day, zone).due_at.to_rfc3339();
        for (day, zone, expected) in [
            ("2027-01-10", "Europe/Paris", "2027-01-10T07:00:00+00:00"),
            // Both days when the clocks change.
            ("2027-03-28", "Europe/Paris", "2027-03-28T06:00:00+00:00"),
            ("2027-10-31", "Europe/Paris", "2027-10-31T07:00:00+00:00"),
            ("2027-01-10", "Indian/Reunion", "2027-01-10T04:00:00+00:00"),
            ("2027-07-10", "Indian/Reunion", "2027-07-10T04:00:00+00:00"),
        ] {
            assert_eq!(utc(&at_eight, day, zone), expected, "{day} {zone}");
        }
        // 2:30 does not exist that day, and is there twice the other one.
        let at_night = rule(0, Unit::Day, Side::Before, "02:30");
        for (day, expected) in [
            ("2027-03-28", "2027-03-28T01:00:00+00:00"),
            ("2027-10-31", "2027-10-31T00:30:00+00:00"),
        ] {
            assert_eq!(utc(&at_night, day, "Europe/Paris"), expected, "{day}");
        }
    }

    #[test]
    fn what_no_rule_can_have_is_refused() {
        let input = |amount, at: &str| DateRuleInput {
            object: "account".to_owned(),
            field: "extended.ends_on".to_owned(),
            amount,
            unit: Unit::Day,
            side: Side::Before,
            at: at.to_owned(),
            timezone: None,
            guard: None,
            when_past: WhenPast::Nothing,
            values: Fills::new(),
        };
        assert!(input(0, "00:00").validated().is_ok());
        assert!(input(3650, "23:59").validated().is_ok());
        for amount in [-1, 3651] {
            let error = input(amount, "08:00").validated().unwrap_err();
            assert_eq!(error.field(), Some("amount"));
        }
        for at in ["", "8:00", "24:00", "08:60", "08:00:00", "8h"] {
            let error = input(1, at).validated().unwrap_err();
            assert_eq!(error.field(), Some("at"), "{at}");
        }
    }

    #[test]
    fn a_departure_follows_its_date() {
        use Outcome::{Forget, Keep, Plan, SendNow, TooLate};
        let asleep = rule(30, Unit::Day, Side::Before, "08:00");
        let eager = Rule {
            when_past: WhenPast::Send,
            ..asleep.clone()
        };
        let now: DateTime<Utc> = "2027-01-15T12:00:00Z".parse().unwrap();
        let at = |day: &str| leaving(&asleep, day, "Europe/Paris");
        let (soon, later, late, other) = (
            at("2027-03-31"),
            at("2027-04-30"),
            at("2027-01-31"),
            at("2027-02-02"),
        );
        let known = |state, from: Leaving| {
            Some(Known {
                state,
                day: from.day,
                local: from.local,
                due_at: from.due_at,
            })
        };
        use State::{Past, Planned, Refused, Sent, Unmet};
        let found = Found::Leaving;
        for (label, rule, before, now_has, typed, expected) in [
            ("a new date", &asleep, None, found(soon), true, Plan),
            ("too late", &asleep, None, found(late), true, TooLate),
            ("at once", &eager, None, found(late), true, SendNow),
            ("not typed now", &eager, None, found(late), false, TooLate),
            ("no date", &eager, None, Found::Nothing, true, Keep),
            (
                "same",
                &asleep,
                known(Planned, soon),
                found(soon),
                true,
                Keep,
            ),
            (
                "moved",
                &asleep,
                known(Planned, soon),
                found(later),
                true,
                Plan,
            ),
            (
                "to the past",
                &asleep,
                known(Planned, soon),
                found(late),
                true,
                TooLate,
            ),
            (
                "waits, though it is due",
                &asleep,
                known(Planned, late),
                found(late),
                false,
                Keep,
            ),
            (
                "emptied",
                &asleep,
                known(Planned, soon),
                Found::Nothing,
                true,
                Forget,
            ),
            (
                "emptied too",
                &asleep,
                known(Past, late),
                Found::Nothing,
                true,
                Forget,
            ),
            (
                "archived",
                &asleep,
                known(Planned, soon),
                Found::Away,
                false,
                Forget,
            ),
            (
                "still past",
                &eager,
                known(Past, late),
                found(late),
                true,
                Keep,
            ),
            (
                "past, then not",
                &asleep,
                known(Past, late),
                found(soon),
                true,
                Plan,
            ),
            (
                "another past",
                &eager,
                known(Past, late),
                found(other),
                true,
                SendNow,
            ),
            ("sent", &eager, known(Sent, late), found(late), true, Keep),
            ("unmet", &eager, known(Unmet, late), found(late), true, Keep),
            (
                "refused, archived",
                &eager,
                known(Refused, late),
                Found::Away,
                true,
                Keep,
            ),
            (
                "sent, emptied",
                &eager,
                known(Sent, late),
                Found::Nothing,
                true,
                Keep,
            ),
            (
                "sent, a later date",
                &asleep,
                known(Sent, late),
                found(soon),
                true,
                Plan,
            ),
            (
                "sent, another past",
                &eager,
                known(Sent, late),
                found(other),
                true,
                SendNow,
            ),
        ] {
            let outcome = outcome(rule, before, now_has, typed, now);
            assert_eq!(outcome, expected, "{label}");
        }
        // Another time zone: what waits moves, even to a moment that is over, and what left
        // does not leave again.
        let there = leaving(&asleep, "2027-03-31", "Indian/Reunion");
        let over = "2027-03-01T05:00:00Z".parse().unwrap();
        let moved = |state, now| outcome(&asleep, known(state, soon), found(there), false, now);
        assert_eq!(moved(Planned, now), Plan);
        assert_eq!(moved(Planned, over), Plan);
        assert_eq!(moved(Sent, now), Keep);
        // Another delay: what left does not leave again, unless it is still to come.
        let sixty = rule(60, Unit::Day, Side::Before, "08:00");
        let sooner = leaving(&sixty, "2027-03-31", "Europe/Paris");
        let again = |now: &str| {
            let now = now.parse().unwrap();
            outcome(&sixty, known(Sent, soon), found(sooner), false, now)
        };
        assert_eq!(again("2027-03-02T00:00:00Z"), Keep);
        assert_eq!(again("2027-01-15T00:00:00Z"), Plan);
    }
}
