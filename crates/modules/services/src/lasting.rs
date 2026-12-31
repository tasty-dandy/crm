//! The services whose caller does what they ask itself: nothing is written here. Waiting
//! takes as long as it says, and only what can stop there and go on later may ask for it.
//! An automation is started by whoever knows what it does for: it does not wait for its
//! end.

use std::time::Duration;

use crm_kernel::culture::Names;
use crm_kernel::processes::{self, Process};
use crm_kernel::{Error, Reason as Common, Result, TenantTx};
use serde_json::Value;
use uuid::Uuid;

use crate::Reason;
use crate::base::{Choice, Expected, Field, Given, Kind};
use crate::call::Inputs;
use crate::native::{CRM, RECORD, refused};

const AMOUNT: &str = "amount";
const UNIT: &str = "unit";
/// Longest wait, in seconds: a year.
const LONGEST: u64 = 365 * DAY;
const DAY: u64 = 24 * 60 * 60;

const UNITS: [(&str, u64, Names); 3] = [
    (
        "minutes",
        60,
        Names::new("minutes", "minutes", "minutos", "Minuten", "minuti"),
    ),
    (
        "hours",
        60 * 60,
        Names::new("heures", "hours", "horas", "Stunden", "ore"),
    ),
    (
        "days",
        DAY,
        Names::new("jours", "days", "días", "Tage", "giorni"),
    ),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lasting {
    Wait,
    StartAutomation,
}

/// What whoever calls does itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asks {
    /// Go on after this time, with nothing open meanwhile.
    Wait(Duration),
    /// Have this automation start on this record.
    Start { automation: String, record: Uuid },
}

impl Lasting {
    pub const ALL: [Self; 2] = [Self::Wait, Self::StartAutomation];

    pub fn key(self) -> &'static str {
        match self {
            Self::Wait => "wait",
            Self::StartAutomation => "start_automation",
        }
    }

    pub fn name(self) -> String {
        format!("{CRM}:{}", self.key())
    }

    pub fn names(self) -> Names {
        match self {
            Self::Wait => Names::new("Attendre", "Wait", "Esperar", "Warten", "Attendere"),
            Self::StartAutomation => Names::new(
                "Lancer un automatisme",
                "Start an automation",
                "Lanzar un automatismo",
                "Automatisierung starten",
                "Lanciare un automatismo",
            ),
        }
    }

    pub fn context(self) -> &'static [Expected] {
        match self {
            Self::Wait => &[],
            Self::StartAutomation => &[Expected::Automation],
        }
    }

    /// Refused if it is not told, or not there any more.
    pub async fn within(self, tx: &mut TenantTx, given: &Given) -> Result<Within> {
        if self == Self::Wait {
            return Ok(Within::Wait);
        }
        let expected = Expected::Automation;
        let name = given.get(expected.key()).filter(|name| !name.is_empty());
        let name = name.ok_or_else(|| refused(Reason::ContextMissing, expected))?;
        let process = processes::find(tx, name).await?;
        let process = process.ok_or_else(|| refused(Reason::ContextUnknown, expected))?;
        let records = tx.records().await?;
        let mut records = records.iter();
        let record = records.find(|record| record.object.name == process.object);
        let record = record.ok_or_else(|| refused(Reason::ContextUnknown, expected))?;
        Ok(Within::Start {
            name: name.clone(),
            field: Box::new(Field {
                object: Some(process.object.clone()),
                ..Field::new(RECORD, record.object.names, Kind::Record).required()
            }),
            process,
        })
    }
}

/// A service, and what it is about.
pub enum Within {
    Wait,
    Start {
        name: String,
        field: Box<Field>,
        process: Process,
    },
}

impl Within {
    pub fn fields(&self) -> Vec<Field> {
        match self {
            Self::Wait => {
                let amount = Names::new("Durée", "Duration", "Duración", "Dauer", "Durata");
                let unit = Names::new("Unité", "Unit", "Unidad", "Einheit", "Unità");
                let choices = UNITS.iter().map(|(key, _, names)| Choice {
                    key: (*key).to_owned(),
                    labels: (*names).into(),
                });
                vec![
                    Field::new(AMOUNT, amount, Kind::Number).required(),
                    Field {
                        choices: choices.collect(),
                        ..Field::new(UNIT, unit, Kind::Choice).required()
                    },
                ]
            }
            Self::Start { field, .. } => vec![Field::clone(field)],
        }
    }

    /// `given` suits the fields.
    pub fn asks(self, given: &Inputs) -> Result<Asks> {
        let missing = || Error::Internal("a field that is required is missing".to_owned());
        match self {
            Self::Wait => match time(given).map_err(|error| error.within("inputs"))? {
                Some(time) => Ok(Asks::Wait(time)),
                None => Err(missing()),
            },
            Self::Start { name, .. } => {
                let record = given.get(RECORD).and_then(Value::as_str);
                let record = record.and_then(|id| Uuid::parse_str(id).ok());
                Ok(Asks::Start {
                    automation: name,
                    record: record.ok_or_else(missing)?,
                })
            }
        }
    }
}

/// How long these values have something wait: a whole number of units, a year at most.
/// None as long as both are not there.
pub fn time(given: &Inputs) -> Result<Option<Duration>> {
    let unit = given.get(UNIT).and_then(Value::as_str);
    let unit = unit.and_then(|unit| UNITS.iter().find(|(key, ..)| *key == unit));
    let (Some((_, seconds, _)), Some(amount)) = (unit, given.get(AMOUNT)) else {
        return Ok(None);
    };
    let max = LONGEST / seconds;
    let amount = amount.as_f64().filter(|amount| amount.fract() == 0.0);
    // Never more than the days of a year in minutes.
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let whole = amount.map(|amount| amount.clamp(0.0, f64::from(u32::MAX)) as u64);
    match whole {
        Some(amount) if (1..=max).contains(&amount) => {
            Ok(Some(Duration::from_secs(amount * seconds)))
        }
        _ => {
            let max = i64::try_from(max).unwrap_or(i64::MAX);
            Err(Error::invalid(Common::OutOfRange { min: 1, max }).on(AMOUNT))
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn wait(amount: Value, unit: &str) -> Inputs {
        Inputs::from_iter([(AMOUNT.to_owned(), amount), (UNIT.to_owned(), unit.into())])
    }

    #[test]
    fn a_wait_is_a_whole_number_of_units() {
        let time = |amount, unit| time(&wait(amount, unit)).unwrap().unwrap().as_secs();
        assert_eq!(time(json!(1), "hours"), 3600);
        assert_eq!(time(json!(30.0), "minutes"), 1800);
        assert_eq!(time(json!(365), "days"), LONGEST);
    }

    #[test]
    fn a_wait_has_an_end() {
        for (amount, unit) in [
            (json!(0), "hours"),
            (json!(-1), "hours"),
            (json!(1.5), "days"),
            (json!(366), "days"),
            (json!(1e30), "minutes"),
        ] {
            let error = time(&wait(amount.clone(), unit)).unwrap_err();
            assert_eq!(error.field(), Some(AMOUNT), "{amount} {unit}");
        }
        assert_eq!(time(&Inputs::new()).unwrap(), None);
    }
}
