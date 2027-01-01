//! How long after it enters a step something happens to a record. Minutes and hours pass the
//! same everywhere; days are those of the calendar: whatever the clocks do meanwhile, they
//! show the same time then, where the tenant is.

use chrono::{DateTime, Days, TimeDelta, Utc};
use chrono_tz::Tz;
use crm_kernel::{Error, Reason as Common, Result, timezone};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Longest one.
const MAX_DAYS: i64 = 3650;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WorkflowDelay")]
pub struct Delay {
    /// Never empty once it is saved.
    #[ts(type = "number | null")]
    pub amount: Option<i64>,
    pub unit: Unit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "WorkflowDelayUnit")]
pub enum Unit {
    Minute,
    Hour,
    Day,
}

impl Delay {
    /// `path`: where it is.
    pub fn validate(&self, path: &str) -> Result<()> {
        let max = MAX_DAYS
            * match self.unit {
                Unit::Day => 1,
                Unit::Hour => 24,
                Unit::Minute => 24 * 60,
            };
        let refused = match self.amount {
            None => Error::invalid(Common::Required),
            Some(amount) if !(1..=max).contains(&amount) => {
                Error::invalid(Common::OutOfRange { min: 1, max })
            }
            Some(_) => return Ok(()),
        };
        Err(refused.on(format!("{path}.amount")))
    }

    /// To compare two of them. A day has as many minutes as most days.
    pub fn minutes(&self) -> i64 {
        let minutes = match self.unit {
            Unit::Minute => 1,
            Unit::Hour => 60,
            Unit::Day => 24 * 60,
        };
        self.amount.unwrap_or_default().saturating_mul(minutes)
    }

    /// When it is over.
    pub fn from(&self, start: DateTime<Utc>, zone: Tz) -> Result<DateTime<Utc>> {
        let amount = self.amount.unwrap_or_default();
        let over = match self.unit {
            Unit::Minute => {
                TimeDelta::try_minutes(amount).and_then(|time| start.checked_add_signed(time))
            }
            Unit::Hour => {
                TimeDelta::try_hours(amount).and_then(|time| start.checked_add_signed(time))
            }
            Unit::Day => {
                let local = start.with_timezone(&zone).naive_local();
                let days = Days::new(u64::try_from(amount).unwrap_or_default());
                let local = local.checked_add_days(days);
                local.map(|local| timezone::moment(zone, local))
            }
        };
        over.ok_or_else(|| Error::Internal("no such date".to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn over(amount: i64, unit: Unit, start: &str) -> String {
        let delay = Delay {
            amount: Some(amount),
            unit,
        };
        let over = delay.from(start.parse().unwrap(), Tz::Europe__Paris);
        over.unwrap().format("%Y-%m-%dT%H:%M").to_string()
    }

    #[test]
    fn days_end_at_the_same_time_whatever_the_clocks_do() {
        // 10:00 in Paris, before and after the change of March 28.
        let start = "2027-03-20T09:00:00Z";
        assert_eq!(over(15, Unit::Day, start), "2027-04-04T08:00");
        assert_eq!(over(15 * 24, Unit::Hour, start), "2027-04-04T09:00");
        assert_eq!(over(90, Unit::Minute, start), "2027-03-20T10:30");
    }

    #[test]
    fn it_is_at_least_one_and_has_an_end() {
        let field = |amount, unit| {
            let refused = Delay { amount, unit }.validate("after").err();
            refused.and_then(|error| error.field().map(str::to_owned))
        };
        for (amount, unit) in [
            (None, Unit::Day),
            (Some(0), Unit::Minute),
            (Some(-3), Unit::Hour),
            (Some(3651), Unit::Day),
        ] {
            assert_eq!(field(amount, unit).as_deref(), Some("after.amount"));
        }
        assert_eq!(field(Some(3650), Unit::Day), None);
        assert_eq!(field(Some(3651), Unit::Hour), None);
    }
}
