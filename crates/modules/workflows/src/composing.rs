//! Texts with holes: « Livrer la tireuse chez {Compte · Nom} ». Whatever needs one writes
//! it the same way: a field that an action fills in today, and any other text of a
//! workflow.
//!
//! - A hole is a [`Hole`], never something found in a text: what people type, in the
//!   settings or in a record, is only ever copied.
//! - Values are written in the reference language of the company, whoever is there.
//! - An empty hole goes away with one of the spaces around it.
//! - Nothing is ever cut: a text that is too long is refused by what it goes in.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use chrono::{NaiveDate, Utc};
use crm_guards::{Catalogue, Information, Kind, Subject};
use crm_kernel::culture::{self, Culture, Labels, Language};
use crm_kernel::{Error, Reason as Common, Result, TenantTx, auth, countries, text};
use crm_presets::{Composed, Fill, Hole, Look, Part, Row};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;
use uuid::Uuid;

use crate::Reason;
use crate::model::copied;
use crate::sources::{self, Target};
use crate::store::changing;
use crate::writing;

/// Between the values of a field that has several.
const BETWEEN: &str = ", ";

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

/// The texts of a value, each with where it is.
pub fn texts(fill: &Fill) -> Vec<(String, &Composed)> {
    match fill {
        Fill::Text { text } => vec![("text".to_owned(), text)],
        Fill::Cases { cases, otherwise } => {
            let cases = cases.iter().enumerate();
            let cases = cases.map(|(rank, case)| (format!("cases[{rank}].text"), &case.text));
            cases.chain([("otherwise".to_owned(), otherwise)]).collect()
        }
        _ => Vec::new(),
    }
}

/// Every hole, with where it is.
pub fn holes(fill: &Fill) -> impl Iterator<Item = (String, &Hole)> {
    texts(fill).into_iter().flat_map(|(path, text)| {
        let parts = text.iter().enumerate();
        parts.filter_map(move |(rank, part)| match part {
            Part::Hole(hole) => Some((format!("{path}[{rank}]"), hole)),
            Part::Text(_) => None,
        })
    })
}

/// Gives a text a single form: no empty part, nor two typed ones in a row.
fn cleaned(parts: Composed) -> Composed {
    let mut kept = Composed::new();
    for part in parts {
        match (part, kept.last_mut()) {
            (Part::Text(more), Some(Part::Text(before))) => before.push_str(&more),
            (Part::Text(text), _) if text.is_empty() => {}
            (Part::Hole(mut hole), _) => {
                hole.otherwise = hole.otherwise.filter(|text| !text.trim().is_empty());
                kept.push(Part::Hole(hole));
            }
            (part, _) => kept.push(part),
        }
    }
    let blank = |part: &Part| matches!(part, Part::Text(text) if text.trim().is_empty());
    if kept.iter().all(blank) {
        kept.clear();
    }
    kept
}

/// Cleans the texts of a value up, and refuses what no text can have.
pub fn clean(fill: &mut Fill) -> Result<()> {
    match fill {
        Fill::Text { text } => *text = cleaned(std::mem::take(text)),
        Fill::Cases { cases, otherwise } => {
            for text in cases
                .iter_mut()
                .map(|case| &mut case.text)
                .chain([otherwise])
            {
                *text = cleaned(std::mem::take(text));
            }
        }
        _ => return Ok(()),
    }
    for (path, text) in texts(fill) {
        for (rank, part) in text.iter().enumerate() {
            let typed = match part {
                Part::Text(typed) => Some(typed),
                Part::Hole(hole) => hole.otherwise.as_ref(),
            };
            if typed.is_some_and(|typed| typed.contains(char::is_control)) {
                let refused = Error::invalid(Common::ForbiddenCharacter);
                return Err(refused.on(format!("{path}[{rank}]")));
            }
        }
    }
    Ok(())
}

/// Refuses cases that choose nothing.
pub fn check_complete(fill: &Fill) -> Result<()> {
    let required = |path: &str| Err(Error::invalid(Common::Required).on(path));
    let Fill::Cases { cases, otherwise } = fill else {
        return Ok(());
    };
    if cases.is_empty() {
        return required("cases");
    }
    if let Some(rank) = cases.iter().position(|case| case.guard.is_empty()) {
        return required(&format!("cases[{rank}].guard"));
    }
    if otherwise.is_empty() && cases.iter().all(|case| case.text.is_empty()) {
        return required("cases[0].text");
    }
    Ok(())
}

/// Whether an information of this kind can be written so.
pub fn suits(kind: Kind, look: Look) -> bool {
    match look {
        Look::AsIs => kind != Kind::Rows,
        Look::Uppercase => !matches!(kind, Kind::Date | Kind::Number | Kind::Rows),
        Look::ShortDate | Look::LongDate => kind == Kind::Date,
        Look::Amount => kind == Kind::Number,
    }
}

/// A part of a text, once its value is read.
#[derive(Debug)]
pub enum Piece<'a> {
    Typed(&'a str),
    /// `None` if there is nothing there.
    Value(Option<String>),
    Unknown(Unknown),
}

/// A hole whose value cannot be told.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "UnknownHole")]
pub struct Unknown {
    source: String,
    why: Why,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "UnknownWhy")]
pub enum Why {
    /// The record is only known when the action is done.
    Later,
    /// The person does not see this record.
    Hidden,
}

/// What a text gives: a single part, unless something is not known.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "WrittenPart")]
pub enum Written {
    Text(String),
    Unknown(Unknown),
}

/// Puts the pieces one after the other. An empty one leaves no double space.
pub fn joined(pieces: Vec<Piece<'_>>) -> Vec<Written> {
    let mut all = Vec::new();
    let mut text = String::new();
    // Something went away after a space, or at the very beginning.
    let mut gone = false;
    for piece in pieces {
        match piece {
            Piece::Typed(typed) => {
                let typed = if gone { typed.trim_start() } else { typed };
                gone &= typed.is_empty();
                text.push_str(typed);
            }
            Piece::Value(Some(value)) => {
                gone = false;
                text.push_str(&value);
            }
            Piece::Value(None) => {
                let start = text.is_empty() && all.is_empty();
                gone = start || text.ends_with(char::is_whitespace);
            }
            Piece::Unknown(unknown) => {
                gone = false;
                if !text.is_empty() {
                    all.push(Written::Text(std::mem::take(&mut text)));
                }
                all.push(Written::Unknown(unknown));
            }
        }
    }
    if !text.is_empty() {
        all.push(Written::Text(text));
    }
    if let Some(Written::Text(first)) = all.first_mut() {
        *first = first.trim_start().to_owned();
    }
    if let Some(Written::Text(last)) = all.last_mut() {
        *last = last.trim_end().to_owned();
    }
    all.retain(|part| !matches!(part, Written::Text(text) if text.is_empty()));
    all
}

/// The whole text, once everything is known. `None` if it is empty.
pub fn whole(pieces: Vec<Piece<'_>>) -> Option<String> {
    match joined(pieces).pop() {
        Some(Written::Text(text)) => Some(text),
        _ => None,
    }
}

/// Writes values in the reference language of a company.
pub struct Writer {
    culture: Culture,
    /// By list, then by key of the value.
    lists: HashMap<String, HashMap<String, Labels>>,
}

impl Writer {
    pub async fn new(tx: &mut TenantTx) -> Result<Self> {
        Ok(Self {
            culture: culture::reference(tx).await?,
            lists: HashMap::new(),
        })
    }

    fn language(&self) -> Language {
        self.culture.language()
    }

    /// In the reference language, or in another one if the company changed it since.
    fn label(&self, labels: &Labels) -> Option<String> {
        let first = || labels.iter().next().map(|(_, name)| name);
        labels
            .get(self.language())
            .or_else(first)
            .map(str::to_owned)
    }

    /// The piece that a hole becomes, with what it leads to.
    pub fn piece<'a>(hole: &Hole, value: Option<String>) -> Piece<'a> {
        let value = value.filter(|text| !text.trim().is_empty());
        Piece::Value(value.or_else(|| hole.otherwise.clone()))
    }

    fn looked(text: String, look: Look) -> String {
        match look {
            Look::Uppercase => text.to_uppercase(),
            _ => text,
        }
    }

    pub fn step(&self, labels: &Labels, look: Look) -> Option<String> {
        self.label(labels).map(|name| Self::looked(name, look))
    }

    pub fn day(&self, day: NaiveDate, look: Look) -> String {
        writing::date(day, look, self.culture)
    }

    /// What a record says in one of its fields.
    pub async fn field(
        &mut self,
        tx: &mut TenantTx,
        row: &Row,
        field: &Information,
        look: Look,
    ) -> Result<Option<String>> {
        let Some(value) = row.value(&field.key) else {
            return Ok(None);
        };
        let items = match value {
            Value::Array(items) => items.as_slice(),
            one => std::slice::from_ref(one),
        };
        let mut all = Vec::with_capacity(items.len());
        for item in items {
            all.extend(self.one(tx, item, field, look).await?);
        }
        let text = all.join(BETWEEN);
        Ok((!text.is_empty()).then(|| Self::looked(text, look)))
    }

    async fn one(
        &mut self,
        tx: &mut TenantTx,
        value: &Value,
        field: &Information,
        look: Look,
    ) -> Result<Option<String>> {
        let text = match value {
            Value::Null => return Ok(None),
            Value::Bool(value) => {
                return Ok(Some(writing::yes_or_no(*value, self.culture).to_owned()));
            }
            Value::Number(_) => return Ok(Some(writing::number(value, look, self.culture))),
            Value::String(text) => text,
            Value::Array(_) | Value::Object(_) => return Ok(None),
        };
        let name = match field.kind {
            Kind::Date => {
                // A moment starts with its day.
                let day = text.get(..10).and_then(|day| day.parse().ok());
                day.map(|day| self.day(day, look))
            }
            Kind::Choice => {
                let mut choices = field.choices.iter();
                let choice = choices.find(|choice| choice.key == text);
                choice.map(|choice| choice.names.get(self.language()).to_owned())
            }
            Kind::Country => countries::name(tx, text, self.language()).await?,
            Kind::List | Kind::Tree => match &field.list {
                Some(list) => self.listed(tx, list, text).await?,
                None => None,
            },
            // The id of someone who left says nothing to anyone.
            Kind::Person => return auth::actor_name(tx, &format!("user:{text}")).await,
            _ => None,
        };
        Ok(Some(name.unwrap_or_else(|| text.clone())))
    }

    async fn listed(&mut self, tx: &mut TenantTx, list: &str, key: &str) -> Result<Option<String>> {
        if !self.lists.contains_key(list) {
            let values = crm_schemas::listed(tx, list).await?.into_iter();
            let values = values.map(|value| (value.key, value.labels)).collect();
            self.lists.insert(list.to_owned(), values);
        }
        let labels = self.lists[list].get(key);
        Ok(labels.and_then(|labels| self.label(labels)))
    }
}

/// A text to try on a record, before it is saved.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ComposeInput {
    /// A text, or one for each case.
    fill: Fill,
    /// Name of the step where it is written.
    #[serde(default)]
    step: Labels,
    /// The field that it goes in, which says how long it can be. Without any, the text is
    /// a name.
    #[serde(default)]
    into: Option<Target>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ComposedText {
    /// Rank of the case that the record is in, from 0. None in none of them.
    #[ts(type = "number | null")]
    case: Option<usize>,
    /// Empty for an empty text.
    parts: Vec<Written>,
    /// Why this text would be refused, as an error tells it.
    refused: Option<Value>,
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
    let (mut case, mut chosen) = (None, "text".to_owned());
    if let Fill::Cases { cases, .. } = &fill {
        "otherwise".clone_into(&mut chosen);
        for (rank, one) in cases.iter().enumerate() {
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
        if place.starts_with("made.") || place.starts_with("event.") {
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
        parts,
        refused,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn fill(value: Value) -> Fill {
        serde_json::from_value(value).unwrap()
    }

    fn value(text: &str) -> Piece<'_> {
        Piece::Value((!text.is_empty()).then(|| text.to_owned()))
    }

    #[test]
    fn an_empty_hole_leaves_no_double_space() {
        use Piece::Typed;
        for (pieces, expected) in [
            (
                vec![Typed("Chez "), value("ACME"), Typed(" à "), value("Lyon")],
                "Chez ACME à Lyon",
            ),
            (
                vec![Typed("Livrer "), value(""), Typed(" demain")],
                "Livrer demain",
            ),
            (vec![value(""), Typed(" demain")], "demain"),
            (vec![Typed("Chez "), value("")], "Chez"),
            (
                vec![Typed("A "), value(""), Typed(" "), value(""), Typed(" B")],
                "A B",
            ),
            (vec![Typed("A "), value(""), Typed(" "), value("B")], "A B"),
            (
                vec![Typed("A "), value(""), value("B"), Typed(" C")],
                "A B C",
            ),
            (vec![Typed("A"), value(""), Typed(" B")], "A B"),
            (vec![Typed("("), value(""), Typed(") B")], "() B"),
            // What someone typed keeps its own spaces.
            (vec![Typed("A "), value("x  y"), Typed("  B")], "A x  y  B"),
        ] {
            assert_eq!(whole(pieces).as_deref(), Some(expected));
        }
        assert_eq!(whole(vec![value(""), Piece::Typed(" "), value("")]), None);
        assert_eq!(whole(Vec::new()), None);
    }

    #[test]
    fn what_is_typed_is_never_a_hole() {
        let typed = "{record.fields.name} {{x}} ${y}";
        let mut one = fill(json!({ "mode": "text", "text": [{ "text": typed }] }));
        clean(&mut one).unwrap();
        assert_eq!(holes(&one).count(), 0);
        let pieces = vec![Piece::Typed(typed), Piece::Typed(" "), value("{Compte}")];
        let expected = format!("{typed} {{Compte}}");
        assert_eq!(whole(pieces), Some(expected));
    }

    #[test]
    fn what_is_not_known_is_said() {
        let unknown = Unknown {
            source: "made.one.fields.name".to_owned(),
            why: Why::Later,
        };
        let pieces = vec![Piece::Typed("Voir "), Piece::Unknown(unknown.clone())];
        let expected = [Written::Text("Voir ".to_owned()), Written::Unknown(unknown)];
        assert_eq!(joined(pieces), expected);
    }

    #[test]
    fn a_text_has_a_single_form() {
        let hole = json!({ "hole": { "source": "record.fields.name", "otherwise": " " } });
        let mut one = fill(json!({ "mode": "text",
            "text": [{ "text": "" }, { "text": "Chez" }, { "text": " " }, hole] }));
        clean(&mut one).unwrap();
        let hole = json!({ "hole": { "source": "record.fields.name", "look": "as_is",
                                     "otherwise": null } });
        let expected = json!({ "mode": "text", "text": [{ "text": "Chez " }, hole] });
        assert_eq!(serde_json::to_value(&one).unwrap(), expected);
        let mut blank = fill(json!({ "mode": "text", "text": [{ "text": "  " }] }));
        clean(&mut blank).unwrap();
        assert_eq!(blank, fill(json!({ "mode": "text", "text": [] })));
        let mut lines = fill(json!({ "mode": "text", "text": [{ "text": "a\nb" }] }));
        assert_eq!(clean(&mut lines).unwrap_err().field(), Some("text[0]"));
    }

    #[test]
    fn cases_choose_something() {
        let text = json!([{ "text": "Oui" }]);
        for (value, place) in [
            (
                json!({ "mode": "cases", "cases": [], "otherwise": text }),
                "cases",
            ),
            (
                json!({ "mode": "cases", "cases": [{ "guard": "", "text": text }] }),
                "cases[0].guard",
            ),
            (
                json!({ "mode": "cases", "cases": [{ "guard": "new" }] }),
                "cases[0].text",
            ),
        ] {
            let refused = check_complete(&fill(value)).unwrap_err();
            assert_eq!(refused.field(), Some(place));
        }
        let one = json!({ "mode": "cases", "cases": [{ "guard": "new", "text": text }] });
        check_complete(&fill(one)).unwrap();
    }

    #[test]
    fn a_look_goes_with_what_it_shows() {
        assert!(suits(Kind::Date, Look::LongDate));
        assert!(suits(Kind::List, Look::Uppercase));
        assert!(suits(Kind::Number, Look::Amount));
        assert!(!suits(Kind::Text, Look::LongDate));
        assert!(!suits(Kind::Date, Look::Uppercase));
        assert!(!suits(Kind::Text, Look::Amount));
    }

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
