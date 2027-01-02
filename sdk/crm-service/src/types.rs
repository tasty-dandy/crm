use alloc::string::{String, ToString};
use core::fmt;
use core::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};
use core::str::FromStr;

use chrono::{Datelike, Days, NaiveDate};
use rust_decimal::{Decimal, RoundingStrategy};

/// A decimal type of the CRM: exact, never a floating point number.
macro_rules! decimal {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub Decimal);

        impl $name {
            pub const ZERO: Self = Self(Decimal::ZERO);

            /// Rounds to this many decimals, the half away from zero: 0.125 gives 0.13.
            pub fn round(self, decimals: u32) -> Self {
                let half = RoundingStrategy::MidpointAwayFromZero;
                let mut rounded = self.0.round_dp_with_strategy(decimals, half);
                // 432 is written 432.00 with two decimals.
                rounded.rescale(decimals);
                Self(rounded)
            }
        }

        impl From<i64> for $name {
            fn from(value: i64) -> Self {
                Self(value.into())
            }
        }

        impl From<Decimal> for $name {
            fn from(value: Decimal) -> Self {
                Self(value)
            }
        }

        impl FromStr for $name {
            type Err = rust_decimal::Error;

            /// Refuses what has more digits than it can keep, rather than round it.
            fn from_str(text: &str) -> Result<Self, Self::Err> {
                Decimal::from_str_exact(text).map(Self)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }

        impl Add for $name {
            type Output = Self;
            fn add(self, other: Self) -> Self {
                Self(self.0 + other.0)
            }
        }

        impl AddAssign for $name {
            fn add_assign(&mut self, other: Self) {
                self.0 += other.0;
            }
        }

        impl Sub for $name {
            type Output = Self;
            fn sub(self, other: Self) -> Self {
                Self(self.0 - other.0)
            }
        }

        impl SubAssign for $name {
            fn sub_assign(&mut self, other: Self) {
                self.0 -= other.0;
            }
        }

        impl Neg for $name {
            type Output = Self;
            fn neg(self) -> Self {
                Self(-self.0)
            }
        }

        impl core::iter::Sum for $name {
            fn sum<I: Iterator<Item = Self>>(all: I) -> Self {
                all.fold(Self::ZERO, Add::add)
            }
        }
    };
}

decimal! {
    /// A number: a quantity, a weight, a rate.
    Number
}
decimal! {
    /// An amount of money. Its currency is the one of the record.
    Amount
}
decimal! {
    /// A percentage, as people write it: `10` is 10 %.
    Percentage
}

impl Percentage {
    /// This part of an amount: 10 % of 480 is 48.
    pub fn of(self, amount: Amount) -> Amount {
        Amount(amount.0 * self.0 / Decimal::ONE_HUNDRED)
    }
}

impl Mul for Number {
    type Output = Self;
    fn mul(self, other: Self) -> Self {
        Self(self.0 * other.0)
    }
}

impl Div for Number {
    type Output = Self;
    fn div(self, other: Self) -> Self {
        Self(self.0 / other.0)
    }
}

impl Mul<Number> for Amount {
    type Output = Self;
    fn mul(self, number: Number) -> Self {
        Self(self.0 * number.0)
    }
}

impl Div<Number> for Amount {
    type Output = Self;
    fn div(self, number: Number) -> Self {
        Self(self.0 / number.0)
    }
}

/// A day, without time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date(pub NaiveDate);

impl Date {
    /// `None` when this day does not exist.
    pub fn new(year: i32, month: u32, day: u32) -> Option<Self> {
        NaiveDate::from_ymd_opt(year, month, day).map(Self)
    }

    pub fn year(self) -> i32 {
        self.0.year()
    }

    pub fn month(self) -> u32 {
        self.0.month()
    }

    pub fn day(self) -> u32 {
        self.0.day()
    }

    pub fn plus_days(self, days: u32) -> Self {
        Self(self.0 + Days::new(days.into()))
    }

    /// How many days from `earlier` to this one.
    pub fn days_since(self, earlier: Self) -> i64 {
        (self.0 - earlier.0).num_days()
    }
}

impl FromStr for Date {
    type Err = chrono::ParseError;

    /// Reads `2027-01-31`.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        NaiveDate::parse_from_str(text, "%Y-%m-%d").map(Self)
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

pub(crate) fn decimal_text(value: Decimal) -> String {
    // No exponent, and no « -0 ».
    if value.is_zero() {
        return value.abs().to_string();
    }
    value.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn amount(text: &str) -> Amount {
        text.parse().unwrap()
    }

    #[test]
    fn amounts_are_exact() {
        // 0.30000000000000004 with floating point.
        assert_eq!(amount("0.1") + amount("0.2"), amount("0.3"));
        let total = amount("19.99") * Number::from(3);
        assert_eq!(total.to_string(), "59.97");
        assert_eq!(Percentage::from(10).of(amount("480.00")), amount("48"));
        assert_eq!(amount("0.125").round(2).to_string(), "0.13");
        assert_eq!(amount("432").round(2).to_string(), "432.00");
        let all = [amount("1.10"), amount("2.20")];
        assert_eq!(all.into_iter().sum::<Amount>(), amount("3.30"));
    }

    #[test]
    fn what_cannot_be_kept_is_refused_rather_than_rounded() {
        let long = "0.12345678901234567890123456789012345";
        assert!(long.parse::<Number>().is_err());
    }

    #[test]
    fn days_are_counted() {
        let end = Date::new(2027, 1, 31).unwrap();
        assert_eq!(end.plus_days(30).to_string(), "2027-03-02");
        assert_eq!(end.plus_days(30).days_since(end), 30);
        assert_eq!(Date::new(2027, 2, 30), None);
        assert_eq!("2027-01-31".parse(), Ok(end));
    }
}
