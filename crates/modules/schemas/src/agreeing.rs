//! What a program has to say that the person agrees with, before it does something that has
//! consequences.

use crm_kernel::Error;
use crm_kernel::building::{Built, Wrong};
use crm_kernel::culture::{Labels, Language, Names};
use crm_kernel::parameters::{Parameter, ParameterKind};
use serde_json::{Map, Value, json};

use crate::{GENERAL, Reason};

pub const CONFIRMED: &str = "confirmed";

pub const CONFIRMED_NAMES: Names = Names::new(
    "Confirmé par la personne",
    "Confirmed by the person",
    "Confirmado por la persona",
    "Von der Person bestätigt",
    "Confermato dalla persona",
);

/// Any of its names rather than none.
fn said(labels: &Labels, language: Language) -> &str {
    let own = labels.get(language).filter(|name| !name.is_empty());
    let any = || labels.iter().map(|(_, name)| name);
    own.or_else(|| any().find(|name| !name.is_empty()))
        .unwrap_or_default()
}

/// Some sentences, one after the other.
pub fn together(all: &[Labels]) -> Labels {
    Labels::in_each(|language| {
        let all: Vec<_> = all.iter().map(|one| said(one, language)).collect();
        all.join(" ")
    })
}

/// A sentence with the names of several things in place of `{names}`.
pub fn naming(sentence: Names, all: &[Labels]) -> Labels {
    Labels::in_each(|language| {
        let all: Vec<_> = all.iter().map(|one| said(one, language)).collect();
        sentence.get(language).replace("{names}", &all.join(", "))
    })
}

/// What the person has to agree with, when there is something.
pub fn confirmed(consequences: &[Labels]) -> Option<Parameter> {
    (!consequences.is_empty()).then(|| {
        Parameter::new(CONFIRMED, CONFIRMED_NAMES, GENERAL, ParameterKind::YesNo)
            .required()
            .help(together(consequences))
    })
}

/// Refuses as long as the person has not agreed.
pub fn check_confirmed(consequences: &[Labels], values: &Map<String, Value>) -> Option<Built> {
    let agreed = consequences.is_empty() || values.get(CONFIRMED) == Some(&json!(true));
    (!agreed).then(|| {
        Built::Wrong(vec![Wrong {
            field: CONFIRMED.to_owned(),
            error: Error::invalid(Reason::ConfirmationNeeded),
        }])
    })
}
