//! What is asked of a field that is worked out from the records that lead to its own.

use std::collections::BTreeMap;

use crm_kernel::culture::{Labels, Names};
use crm_kernel::parameters::{Parameter, ParameterChoice, ParameterKind};
use crm_kernel::{Error, Result, TenantTx};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::calculated::Book;
use crate::field_building::{TYPE, text};
use crate::formula::{self, Gathering, Kind, Piece, Related};
use crate::formulas::{FormulaSource, sources};
use crate::{Field, Table};

/// The table of these records, then their link: `m_sales.order:extended.account`.
const FROM: &str = "gathered_from";
const GUARD: &str = "gathered_guard";
const GATHERING: &str = "gathering";
const OF: &str = "gathered_of";

const FROM_NAMES: Names = Names::new(
    "Regarder",
    "Look at",
    "Mirar",
    "Betrachtete Einträge",
    "Guardare",
);
const GUARD_NAMES: Names = Names::new(
    "Seulement celles où",
    "Only those where",
    "Solo aquellas donde",
    "Nur wenn",
    "Solo quelle dove",
);
const GUARD_HELP: Names = Names::new(
    "Vide : toutes. Les fiches archivées ne comptent jamais.",
    "Empty: all of them. Archived records never count.",
    "Vacío: todas. Las fichas archivadas nunca cuentan.",
    "Leer: alle. Archivierte Einträge zählen nie.",
    "Vuoto: tutte. Le schede archiviate non contano mai.",
);
const GATHERING_NAMES: Names = Names::new("Faire", "Do", "Hacer", "Berechnen", "Fare");
const OF_NAMES: Names = Names::new("De", "Of", "De", "Von", "Di");

const NUMBERS: [(&str, Names); 5] = [
    (
        "count",
        Names::new("Compter", "Count", "Contar", "Zählen", "Contare"),
    ),
    (
        "sum",
        Names::new("La somme", "The sum", "La suma", "Die Summe", "La somma"),
    ),
    (
        "average",
        Names::new(
            "La moyenne",
            "The average",
            "La media",
            "Der Durchschnitt",
            "La media",
        ),
    ),
    (
        "smallest",
        Names::new(
            "Le plus petit",
            "The smallest",
            "El más pequeño",
            "Der kleinste Wert",
            "Il più piccolo",
        ),
    ),
    (
        "largest",
        Names::new(
            "Le plus grand",
            "The largest",
            "El más grande",
            "Der größte Wert",
            "Il più grande",
        ),
    ),
];
const DATES: [(&str, Names); 2] = [
    (
        "first",
        Names::new(
            "La première date",
            "The first date",
            "La primera fecha",
            "Das erste Datum",
            "La prima data",
        ),
    ),
    (
        "last",
        Names::new(
            "La dernière date",
            "The last date",
            "La última fecha",
            "Das letzte Datum",
            "L'ultima data",
        ),
    ),
];

/// What can be gathered for a field of this table. Nothing when no record leads there.
pub async fn offered(
    tx: &mut TenantTx,
    known: &'static [Table],
    table: &Table,
    field: Option<Uuid>,
) -> Result<Vec<FormulaSource>> {
    let book = Book::read(tx).await?;
    match book.place(table.target) {
        Some(place) => sources(tx, known, &book, place, field).await,
        None => Ok(Vec::new()),
    }
}

/// `given`: what a program said so far, of each field. What is asked of each of these
/// parameters in turn is up to the caller.
pub fn parameters(
    sources: &[FormulaSource],
    given: &[&Map<String, Value>],
    group: &'static str,
) -> Vec<Parameter> {
    let name = |source: &FormulaSource| {
        let same = sources.iter().filter(|one| one.from == source.from);
        match &source.through {
            Some(link) if same.count() > 1 => Labels::in_each(|language| {
                let of = |labels: &Labels| {
                    let any = || labels.iter().next().map(|(_, name)| name);
                    labels
                        .get(language)
                        .or_else(any)
                        .unwrap_or_default()
                        .to_owned()
                };
                format!("{} ({})", of(&source.labels), of(link))
            }),
            _ => source.labels.clone(),
        }
    };
    let from = Parameter::new(FROM, FROM_NAMES, group, ParameterKind::Choice).required();
    let all = sources
        .iter()
        .map(|one| ParameterChoice::new(place_of(one), name(one)));
    let mut asked = vec![from.choices(all.collect())];

    // Those of what was said. All of them until then.
    let said: Vec<&str> = given.iter().filter_map(|given| text(given, FROM)).collect();
    let read: Vec<&FormulaSource> = sources
        .iter()
        .filter(|one| said.is_empty() || said.contains(&place_of(one).as_str()))
        .collect();
    let guards = read.iter().flat_map(|one| &one.guards);
    let guards = guards.map(|one| (one.key.clone(), one.labels.clone()));
    let guard = Parameter::new(GUARD, GUARD_NAMES, group, ParameterKind::Choice);
    asked.push(guard.choices(once(guards)).help(GUARD_HELP));

    for (types, kind, ways) in [
        (&["number"], Kind::Number, &NUMBERS[..]),
        (&["date"], Kind::Date, &DATES[..]),
    ] {
        let gathering = Parameter::new(GATHERING, GATHERING_NAMES, group, ParameterKind::Choice);
        let ways = ways
            .iter()
            .map(|(key, names)| ParameterChoice::new(*key, *names));
        let gathering = gathering.required().choices(ways.collect());
        asked.push(gathering.when(TYPE, types));
        let fields = read.iter().flat_map(|one| &one.fields);
        let fields = fields.filter(|one| one.kind == kind);
        let fields = fields.map(|one| (one.key.clone(), one.labels.clone()));
        let of = Parameter::new(OF, OF_NAMES, group, ParameterKind::Choice).required();
        let of = of.choices(once(fields));
        let of = of.when(TYPE, types);
        asked.push(of.when(
            GATHERING,
            &["sum", "average", "smallest", "largest", "first", "last"],
        ));
    }
    asked
}

fn place_of(source: &FormulaSource) -> String {
    format!("{}:{}", source.from, source.link)
}

/// Each key once: two links can lead here from the same records.
fn once(all: impl Iterator<Item = (String, Labels)>) -> Vec<ParameterChoice> {
    let all: BTreeMap<_, _> = all.collect();
    let all = all.into_iter();
    all.map(|(key, names)| ParameterChoice::new(key, names))
        .collect()
}

/// What a field has of it, in these parameters. None if it is not worked out so.
pub fn start(field: Option<&Field>) -> Option<Vec<(&'static str, Value)>> {
    let related = formula::related(field?.formula.as_deref()?)?;
    let from = format!("{}:{}", related.from, related.link);
    Some(vec![
        (FROM, json!(from)),
        (GUARD, json!(related.guard)),
        (GATHERING, json!(related.gathering)),
        (OF, json!(related.of)),
    ])
}

/// The formula that these parameters tell.
pub fn formula(values: &Map<String, Value>) -> Result<Vec<Piece>> {
    let missing = |key: &'static str| Error::invalid(crm_kernel::Reason::Required).on(key);
    let from = text(values, FROM).and_then(|from| from.split_once(':'));
    let (from, link) = from.ok_or_else(|| missing(FROM))?;
    let gathering = values.get(GATHERING).cloned().unwrap_or_default();
    let gathering: Gathering = serde_json::from_value(gathering).map_err(|_| missing(GATHERING))?;
    let of = match gathering {
        Gathering::Count => None,
        _ => Some(text(values, OF).ok_or_else(|| missing(OF))?.to_owned()),
    };
    Ok(vec![Piece::Related(Related {
        from: from.to_owned(),
        link: link.to_owned(),
        guard: text(values, GUARD).map(str::to_owned),
        gathering,
        of,
    })])
}

/// The same refusal, on the parameter that it is about.
pub fn refused(error: Error) -> Error {
    let on = match error.field() {
        Some("formula[0].from" | "formula[0].link") => FROM,
        Some("formula[0].guard") => GUARD,
        Some("formula[0].of") => OF,
        _ => return error,
    };
    error.on(on)
}
