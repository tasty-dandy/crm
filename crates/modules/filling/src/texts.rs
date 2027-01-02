//! Texts with holes: « Livrer la tireuse chez {Compte · Nom} ». Whatever needs one writes
//! it the same way: a field that an action or an event is given, the question of a button.
//!
//! - A hole is a [`Hole`], never something found in a text: what people type, in the
//!   settings or in a record, is only ever copied.
//! - Values are written in the reference language of the company, whoever is there.
//! - An empty hole goes away with one of the spaces around it.
//! - Nothing is ever cut: a text that is too long is refused by what it goes in.

use std::collections::HashMap;

use chrono::NaiveDate;
use crm_guards::{Information, Kind};
use crm_kernel::culture::{self, Culture, Labels, Language};
use crm_kernel::{Error, Reason as Common, Result, TenantTx, auth, countries};
use crm_presets::{Composed, Fill, Hole, Look, Part, Row};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use crate::writing;

/// Between the values of a field that has several.
const BETWEEN: &str = ", ";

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

/// The holes of a text, each with its rank.
pub fn holes_of(text: &Composed) -> impl Iterator<Item = (usize, &Hole)> {
    let parts = text.iter().enumerate();
    parts.filter_map(|(rank, part)| match part {
        Part::Hole(hole) => Some((rank, hole)),
        Part::Text(_) => None,
    })
}

/// Every hole, with where it is.
pub fn holes(fill: &Fill) -> impl Iterator<Item = (String, &Hole)> {
    texts(fill).into_iter().flat_map(|(path, text)| {
        holes_of(text).map(move |(rank, hole)| (format!("{path}[{rank}]"), hole))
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

/// Cleans a text up, and refuses what none can have. The error tells the part.
pub fn clean_text(text: &mut Composed) -> Result<()> {
    *text = cleaned(std::mem::take(text));
    for (rank, part) in text.iter().enumerate() {
        let typed = match part {
            Part::Text(typed) => Some(typed),
            Part::Hole(hole) => hole.otherwise.as_ref(),
        };
        if typed.is_some_and(|typed| typed.contains(char::is_control)) {
            return Err(Error::invalid(Common::ForbiddenCharacter).on(format!("[{rank}]")));
        }
    }
    Ok(())
}

/// The same for the texts of a value.
pub fn clean(fill: &mut Fill) -> Result<()> {
    match fill {
        Fill::Text { text } => clean_text(text).map_err(|error| error.within("text")),
        Fill::Cases { cases, otherwise } => {
            for (rank, case) in cases.iter_mut().enumerate() {
                let cleaned = clean_text(&mut case.text);
                cleaned.map_err(|error| error.within(&format!("cases[{rank}].text")))?;
            }
            clean_text(otherwise).map_err(|error| error.within("otherwise"))
        }
        _ => Ok(()),
    }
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

/// A text as a program writes it: « Livrer chez {record.fields.name} ». After the source,
/// how it is written and what is there instead when it is empty, if they are not the usual
/// ones: `{record.extended.due|long_date|bientôt}`. A `\\` goes before a brace that is no
/// hole.
pub fn spelled(text: &Composed) -> String {
    let typed = |text: &str| {
        let plain = text.replace('\\', "\\\\");
        plain.replace('{', "\\{").replace('}', "\\}")
    };
    let parts = text.iter().map(|part| match part {
        Part::Text(text) => typed(text),
        Part::Hole(hole) => {
            let look = match hole.look {
                Look::AsIs => String::new(),
                look => name_of(look),
            };
            let otherwise = hole.otherwise.as_deref().map(typed);
            match (look.as_str(), otherwise) {
                ("", None) => format!("{{{}}}", hole.source),
                (look, None) => format!("{{{}|{look}}}", hole.source),
                (look, Some(otherwise)) => format!("{{{}|{look}|{otherwise}}}", hole.source),
            }
        }
    });
    parts.collect()
}

fn name_of(look: Look) -> String {
    let name = serde_json::to_value(look).unwrap_or_default();
    name.as_str().unwrap_or_default().to_owned()
}

/// What [`spelled`] says, back. A brace that nothing closes is only a brace.
pub fn read(text: &str) -> Result<Composed> {
    let mut parts = Composed::new();
    let mut typed = String::new();
    let mut hole: Option<String> = None;
    let mut all = text.chars().peekable();
    while let Some(one) = all.next() {
        let escaped = match one {
            '\\' => all.next_if(|next| matches!(next, '\\' | '{' | '}')),
            _ => None,
        };
        match (escaped, one, &mut hole) {
            (Some(next), _, Some(hole)) => hole.push(next),
            (Some(next), _, None) => typed.push(next),
            (None, '{', None) => hole = Some(String::new()),
            (None, '}', Some(inside)) => {
                parts.push(Part::Text(std::mem::take(&mut typed)));
                parts.push(Part::Hole(hole_of(inside)?));
                hole = None;
            }
            (None, one, Some(hole)) => hole.push(one),
            (None, one, None) => typed.push(one),
        }
    }
    if let Some(inside) = hole {
        typed.push('{');
        typed.push_str(&inside);
    }
    parts.push(Part::Text(typed));
    Ok(cleaned(parts))
}

fn hole_of(inside: &str) -> Result<Hole> {
    let mut told = inside.splitn(3, '|');
    let source = told.next().unwrap_or_default().trim().to_owned();
    let look = match told.next().map(str::trim) {
        None | Some("") => Look::AsIs,
        Some(look) => serde_json::from_value(Value::from(look))
            .map_err(|_| Error::invalid(crate::Reason::UnsuitedLook))?,
    };
    let otherwise = told.next().map(str::to_owned);
    Ok(Hole {
        source,
        look,
        otherwise,
    })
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
    pub source: String,
    pub why: Why,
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
        match row.value(&field.key) {
            Some(value) => self.value(tx, value, field, look).await,
            None => Ok(None),
        }
    }

    /// The same for a value that was read already.
    pub async fn value(
        &mut self,
        tx: &mut TenantTx,
        value: &Value,
        field: &Information,
        look: Look,
    ) -> Result<Option<String>> {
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
    fn a_program_writes_a_text_as_it_reads_it() {
        for text in [
            "Livrer chez {record.fields.name}, vite",
            "{record.fields.name}{record.extended.due|long_date}",
            "{record.extended.due|long_date|bientôt} {record.fields.name||inconnu}",
            r"Un \{faux trou\} et \\ une barre",
            "Rien",
        ] {
            assert_eq!(spelled(&read(text).unwrap()), text);
        }
        assert_eq!(read("{a").unwrap(), vec![Part::Text("{a".to_owned())]);
        assert!(read("").unwrap().is_empty());
        assert!(read("{record.fields.name|huge}").is_err());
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
}
