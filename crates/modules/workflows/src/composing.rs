//! The texts with holes of a workflow, where a hole can also read the step: see
//! [`crm_filling::texts`].

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use chrono::Utc;
use crm_filling::changing;
pub use crm_filling::texts::{
    Piece, Unknown, Why, Writer, Written, check_complete, clean, holes, joined, suits, texts, whole,
};
use crm_guards::{Catalogue, Subject};
use crm_kernel::culture::Labels;
use crm_kernel::{Error, Result, TenantTx, text};
use crm_presets::{Fill, Part, Row};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;
use uuid::Uuid;

use crate::Reason;
use crate::model::copied;
use crate::person::PERSON;
use crate::sources::{self, Target};

/// What a step says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepFact {
    Name,
    /// The days when the record entered it, and left it.
    Entered,
    Left,
}

/// Where the value of a hole is.
#[derive(Debug, PartialEq, Eq)]
pub enum Origin<'a> {
    Step(StepFact),
    /// The place of a record, and the key of a field there.
    Field(&'a str, &'a str),
}

/// `None` for what means nothing.
pub fn origin(source: &str) -> Option<Origin<'_>> {
    Some(match source {
        "step.name" => Origin::Step(StepFact::Name),
        "step.entered" => Origin::Step(StepFact::Entered),
        "step.left" => Origin::Step(StepFact::Left),
        _ => {
            let (place, key) = copied(source)?;
            Origin::Field(place, key)
        }
    })
}

/// A text to try on a record, before it is saved.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ComposeInput {
    /// A text, or one for each case.
    pub fill: Fill,
    /// Name of the step where it is written.
    #[serde(default)]
    pub step: Labels,
    /// The field that it goes in, which says how long it can be. Without any, the text is
    /// a name.
    #[serde(default)]
    pub into: Option<Target>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ComposedText {
    /// Rank of the case that the record is in, from 0. None in none of them.
    #[ts(type = "number | null")]
    pub case: Option<usize>,
    /// Those before it that a record alone does not tell: their guard is about the event, or
    /// about the record that it was sent from. The text is the one if none of them is met.
    #[ts(type = "Array<number>")]
    pub unsure: Vec<usize>,
    /// Empty for an empty text.
    pub parts: Vec<Written>,
    /// Why this text would be refused, as an error tells it.
    pub refused: Option<Value>,
}

/// What a text gives for a record, as this person sees it: what they cannot read is said
/// to be so, and never told.
pub async fn compose(
    tx: &mut TenantTx,
    object: &str,
    id: Uuid,
    input: ComposeInput,
) -> Result<ComposedText> {
    let ComposeInput {
        mut fill,
        step,
        into,
    } = input;
    clean(&mut fill).map_err(|error| error.within("fill"))?;
    let catalogue = Catalogue::load(tx).await?;
    let record = catalogue.record(object).map_err(|_| Error::NotFound)?;
    let ctx = tx.context().clone();
    let row = crm_presets::row(tx, &ctx, record, id).await?;
    let row = row.ok_or(Error::NotFound)?;
    let (mut case, mut chosen, mut unsure) = (None, "text".to_owned(), Vec::new());
    if let Fill::Cases { cases, .. } = &fill {
        "otherwise".clone_into(&mut chosen);
        for (rank, one) in cases.iter().enumerate() {
            // One that is not there is refused below.
            let about = crm_guards::object_of(tx, &one.guard).await?;
            if about.is_some_and(|about| about != object) {
                unsure.push(rank);
                continue;
            }
            let met = crm_guards::is_met(tx, &ctx, &one.guard, object, Subject::Saved(id), None);
            if met
                .await
                .map_err(|error| error.on(format!("fill.cases[{rank}].guard")))?
            {
                (case, chosen) = (Some(rank), format!("cases[{rank}].text"));
                break;
            }
        }
    }
    let mut all = texts(&fill).into_iter();
    let found = all.find(|(path, _)| *path == chosen);
    let (_, text) = found.ok_or_else(|| Error::invalid(Reason::UnsuitedSource).on("fill"))?;

    let mut writer = Writer::new(tx).await?;
    let mut pieces = Vec::with_capacity(text.len());
    // Those already read: `None` for one that this person does not see.
    let mut rows: HashMap<Uuid, Option<Row>> = HashMap::new();
    for (rank, part) in text.iter().enumerate() {
        let hole = match part {
            Part::Text(typed) => {
                pieces.push(Piece::Typed(typed));
                continue;
            }
            Part::Hole(hole) => hole,
        };
        let refused = |reason| Error::invalid(reason).on(format!("fill.{chosen}[{rank}]"));
        let unknown = |why| {
            Piece::Unknown(Unknown {
                source: hole.source.clone(),
                why,
            })
        };
        let (place, key) = match origin(&hole.source) {
            None => return Err(refused(Reason::UnknownSource)),
            Some(Origin::Step(fact)) => {
                let value = match fact {
                    StepFact::Name => writer.step(&step, hole.look),
                    _ => Some(writer.day(Utc::now().date_naive(), hole.look)),
                };
                pieces.push(Writer::piece(hole, value));
                continue;
            }
            Some(Origin::Field(place, key)) => (place, key),
        };
        let later = [
            "made.", "result.", "event.", "origin.", "started.", "arrived.",
        ];
        if place == PERSON || later.iter().any(|start| place.starts_with(start)) {
            pieces.push(unknown(Why::Later));
            continue;
        }
        let there = match sources::followed(&catalogue, object, place) {
            None => return Err(refused(Reason::UnknownSource)),
            Some((there, column)) => {
                let field = changing(&catalogue, there, key);
                let field = field.ok_or_else(|| refused(Reason::UnknownSource))?;
                let Some(column) = column else {
                    let value = writer.field(tx, &row, field, hole.look).await?;
                    pieces.push(Writer::piece(hole, value));
                    continue;
                };
                let id = row.value(column).and_then(|id| id.as_str()?.parse().ok());
                id.map(|id: Uuid| (there, id, field))
            }
        };
        let Some((there, id, field)) = there else {
            pieces.push(Writer::piece(hole, None));
            continue;
        };
        let seen = match rows.entry(id) {
            Entry::Occupied(seen) => seen.into_mut(),
            Entry::Vacant(place) => {
                let record = catalogue.record(there).map_err(Error::conflict)?;
                place.insert(crm_presets::row(tx, &ctx, record, id).await?)
            }
        };
        pieces.push(match seen {
            None => unknown(Why::Hidden),
            Some(row) => {
                let value = writer.field(tx, row, field, hole.look).await?;
                Writer::piece(hole, value)
            }
        });
    }
    let parts = joined(pieces);
    let known = match parts.as_slice() {
        [] => Some(""),
        [Written::Text(text)] => Some(text.as_str()),
        // Nothing can be said of a text that is not whole.
        _ => None,
    };
    let refused = match (known, into) {
        (None, _) => Ok(()),
        (Some(known), Some(target)) => target.check(tx, &catalogue, known).await,
        (Some(known), None) => text::optional("text", Some(known.to_owned())).map(drop),
    };
    let refused = match refused {
        Ok(()) => None,
        Err(error) => match error.reason() {
            Some(reason) => Some(Value::Object(reason.clone())),
            None => return Err(error),
        },
    };
    Ok(ComposedText {
        case,
        unsure,
        parts,
        refused,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hole_says_where_its_value_is() {
        assert_eq!(origin("step.name"), Some(Origin::Step(StepFact::Name)));
        assert_eq!(
            origin("record.extended.site.fields.name"),
            Some(Origin::Field("record.extended.site", "name"))
        );
        assert_eq!(origin("step.other"), None);
    }
}
