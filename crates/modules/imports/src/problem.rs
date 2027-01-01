//! What is wrong with a row. Codes for the programs and, for people, the only sentences that
//! the server writes here: the same ones are in the file of the refused rows, on the screen and
//! in the answers of the API.

use crm_kernel::Reason as Common;
use crm_kernel::culture::{Labels, Language};
use crm_kernel::events::StepFailure;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use uuid::Uuid;

/// As it is saved.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Problem {
    /// Title of the column, if it is about one.
    pub column: Option<String>,
    /// `reason`, and what explains it.
    pub refusal: Map<String, Value>,
}

/// What is wrong, besides what the records themselves refuse.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum Wrong {
    NotADate {
        value: String,
    },
    NotANumber {
        value: String,
    },
    NotYesOrNo {
        value: String,
    },
    /// Neither a value of the list, nor a word of the import.
    UnknownWord {
        value: String,
    },
    WithdrawnWord {
        value: String,
    },
    /// A link finds none, among those that the person sees.
    NoRecord {
        value: String,
    },
    SeveralRecords {
        value: String,
    },
    /// The spreadsheet could not calculate it.
    FormulaFailed {
        value: String,
    },
    /// The same record is earlier in the file.
    SameRow {
        number: i32,
    },
    /// Two rules find two records. Without the names of those that the person does not see.
    TwoRecords {
        rules: Vec<Labels>,
        records: Vec<Record>,
    },
    ArchivedRecord {
        record: Option<Record>,
    },
    HiddenRecord,
    /// When an import is undone.
    ChangedSince,
}

#[derive(Clone, Debug, Serialize)]
pub struct Record {
    pub id: Uuid,
    pub name: String,
}

impl Problem {
    pub fn new(column: Option<&str>, why: impl Serialize) -> Self {
        let refusal = match serde_json::to_value(why) {
            Ok(Value::Object(refusal)) => refusal,
            _ => Map::new(),
        };
        Self {
            column: column.map(str::to_owned),
            refusal,
        }
    }

    /// `column_of`: the title of the column that fills a field.
    pub fn refused(failure: StepFailure, column_of: impl Fn(&str) -> Option<String>) -> Self {
        match failure {
            StepFailure::Refused { field, refusal } => Self {
                column: field.and_then(|field| column_of(&field).or(Some(field))),
                refusal,
            },
            _ => Self::new(None, json!({ "reason": "unsaved" })),
        }
    }

    pub fn reason(&self) -> &str {
        let reason = self.refusal.get("reason");
        reason.and_then(Value::as_str).unwrap_or_default()
    }

    pub fn text(&self, language: Language) -> String {
        let why = sentence(&self.refusal, language);
        match &self.column {
            Some(column) => match language {
                Language::Fr => format!("{column} : {why}"),
                _ => format!("{column}: {why}"),
            },
            None => capital(&why),
        }
    }
}

fn capital(text: &str) -> String {
    let mut letters = text.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// French, English, Spanish, German, Italian, as in [`crm_kernel::culture::Names`].
type Texts = [&'static str; 5];

fn sentence(refusal: &Map<String, Value>, language: Language) -> String {
    let said = |key: &str| match refusal.get(key) {
        Some(Value::String(text)) => text.clone(),
        None | Some(Value::Null) => String::new(),
        // « 0 », and not « 0.0 ».
        Some(Value::Number(number)) => number.as_f64().unwrap_or_default().to_string(),
        Some(other) => other.to_string(),
    };
    let has = |key: &str| refusal.get(key).is_some_and(|value| !value.is_null());
    let named = |value: &Value| {
        let labels: Option<Labels> = serde_json::from_value(value.clone()).ok();
        let labels = labels.unwrap_or_default();
        let any = labels.iter().next().map(|(_, name)| name);
        labels
            .get(language)
            .or(any)
            .unwrap_or_default()
            .trim_end_matches('.')
            .to_owned()
    };
    let list = |key: &str| {
        let all = refusal.get(key).and_then(Value::as_array);
        all.into_iter().flatten()
    };
    let names = |key: &str| list(key).map(named).collect::<Vec<_>>().join(", ");
    let name = |key: &str| {
        let name = refusal.get(key).and_then(|one| one.get("name"));
        name.and_then(Value::as_str).unwrap_or_default().to_owned()
    };
    let reason = refusal.get("reason").and_then(Value::as_str);
    let texts: Texts = match reason.unwrap_or_default() {
        "not_a_date" => [
            "« {value} » n'est pas une date",
            "“{value}” is not a date",
            "«{value}» no es una fecha",
            "„{value}“ ist kein Datum",
            "«{value}» non è una data",
        ],
        "not_a_number" => [
            "« {value} » n'est pas un nombre",
            "“{value}” is not a number",
            "«{value}» no es un número",
            "„{value}“ ist keine Zahl",
            "«{value}» non è un numero",
        ],
        "not_yes_or_no" => [
            "« {value} » ne veut dire ni oui ni non",
            "“{value}” means neither yes nor no",
            "«{value}» no significa ni sí ni no",
            "„{value}“ bedeutet weder Ja noch Nein",
            "«{value}» non significa né sì né no",
        ],
        "unknown_word" => [
            "« {value} » n'est pas dans la liste",
            "“{value}” is not in the list",
            "«{value}» no está en la lista",
            "„{value}“ steht nicht in der Liste",
            "«{value}» non è nell'elenco",
        ],
        "withdrawn_word" => [
            "« {value} » a été retirée de la liste",
            "“{value}” was removed from the list",
            "«{value}» se ha retirado de la lista",
            "„{value}“ wurde aus der Liste entfernt",
            "«{value}» è stato tolto dall'elenco",
        ],
        "no_record" => [
            "aucune fiche trouvée pour « {value} »",
            "no record found for “{value}”",
            "ninguna ficha encontrada para «{value}»",
            "kein Datensatz für „{value}“ gefunden",
            "nessuna scheda trovata per «{value}»",
        ],
        "several_records" => [
            "plusieurs fiches trouvées pour « {value} »",
            "several records found for “{value}”",
            "varias fichas encontradas para «{value}»",
            "mehrere Datensätze für „{value}“ gefunden",
            "più schede trovate per «{value}»",
        ],
        "formula_failed" => [
            "la formule de cette case est en erreur ({value})",
            "the formula of this cell failed ({value})",
            "la fórmula de esta celda da error ({value})",
            "die Formel dieser Zelle ist fehlerhaft ({value})",
            "la formula di questa cella è in errore ({value})",
        ],
        "same_row" => [
            "même fiche que la ligne {number} du fichier",
            "same record as row {number} of the file",
            "misma ficha que la fila {number} del archivo",
            "derselbe Datensatz wie in Zeile {number} der Datei",
            "stessa scheda della riga {number} del file",
        ],
        "two_records" => [
            "correspond à deux fiches différentes, par les règles « {rules} »{records}",
            "matches two different records, by the rules “{rules}”{records}",
            "corresponde a dos fichas distintas, por las reglas «{rules}»{records}",
            "entspricht zwei verschiedenen Datensätzen, nach den Regeln „{rules}“{records}",
            "corrisponde a due schede diverse, per le regole «{rules}»{records}",
        ],
        "archived_record" if has("record") => [
            "la fiche « {record} » est archivée",
            "the record “{record}” is archived",
            "la ficha «{record}» está archivada",
            "der Datensatz „{record}“ ist archiviert",
            "la scheda «{record}» è archiviata",
        ],
        "archived_record" => [
            "cette fiche est archivée",
            "this record is archived",
            "esta ficha está archivada",
            "dieser Datensatz ist archiviert",
            "questa scheda è archiviata",
        ],
        "hidden_record" => [
            "cette fiche existe déjà, et vous ne pouvez pas la voir",
            "this record already exists, and you cannot see it",
            "esta ficha ya existe y no puede verla",
            "dieser Datensatz existiert bereits, und Sie können ihn nicht sehen",
            "questa scheda esiste già e non può vederla",
        ],
        "changed_since" => [
            "modifiée depuis",
            "changed since",
            "modificada desde entonces",
            "seitdem geändert",
            "modificata da allora",
        ],
        "required" => [
            "à remplir",
            "required",
            "obligatorio",
            "auszufüllen",
            "da compilare",
        ],
        "too_long" => [
            "{max} caractères au maximum",
            "{max} characters at most",
            "{max} caracteres como máximo",
            "höchstens {max} Zeichen",
            "al massimo {max} caratteri",
        ],
        "forbidden_character" => [
            "contient un caractère interdit",
            "has a forbidden character",
            "contiene un carácter prohibido",
            "enthält ein unzulässiges Zeichen",
            "contiene un carattere vietato",
        ],
        "off_norm" => [
            "{messages}. Exemple : {example}",
            "{messages}. Example: {example}",
            "{messages}. Ejemplo: {example}",
            "{messages}. Beispiel: {example}",
            "{messages}. Esempio: {example}",
        ],
        "off_format" => [
            "n'a pas la forme attendue. Exemple : {example}",
            "is not written as expected. Example: {example}",
            "no tiene la forma esperada. Ejemplo: {example}",
            "hat nicht die erwartete Form. Beispiel: {example}",
            "non ha la forma attesa. Esempio: {example}",
        ],
        "number_out_of_range" | "date_out_of_range" if !has("min") => [
            "au plus {max}",
            "at most {max}",
            "como máximo {max}",
            "höchstens {max}",
            "al massimo {max}",
        ],
        "number_out_of_range" | "date_out_of_range" if !has("max") => [
            "au moins {min}",
            "at least {min}",
            "como mínimo {min}",
            "mindestens {min}",
            "almeno {min}",
        ],
        "number_out_of_range" | "date_out_of_range" => [
            "entre {min} et {max}",
            "between {min} and {max}",
            "entre {min} y {max}",
            "zwischen {min} und {max}",
            "tra {min} e {max}",
        ],
        "duplicate" if has("record") => [
            "la fiche « {record} » a déjà la même valeur dans « {fields} »",
            "the record “{record}” already has the same value in “{fields}”",
            "la ficha «{record}» ya tiene el mismo valor en «{fields}»",
            "der Datensatz „{record}“ hat bereits denselben Wert in „{fields}“",
            "la scheda «{record}» ha già lo stesso valore in «{fields}»",
        ],
        "duplicate" => [
            "une autre fiche a déjà la même valeur dans « {fields} »",
            "another record already has the same value in “{fields}”",
            "otra ficha ya tiene el mismo valor en «{fields}»",
            "ein anderer Datensatz hat bereits denselben Wert in „{fields}“",
            "un'altra scheda ha già lo stesso valore in «{fields}»",
        ],
        "value_taken" => [
            "une autre fiche vient de prendre cette valeur",
            "another record has just taken this value",
            "otra ficha acaba de tomar este valor",
            "ein anderer Datensatz hat diesen Wert gerade übernommen",
            "un'altra scheda ha appena preso questo valore",
        ],
        "linked_record_off_guard" => [
            "la fiche ne remplit pas « {guard} »",
            "the record does not meet “{guard}”",
            "la ficha no cumple «{guard}»",
            "der Datensatz erfüllt „{guard}“ nicht",
            "la scheda non soddisfa «{guard}»",
        ],
        "value_archived" => [
            "cette valeur a été retirée de la liste",
            "this value was removed from the list",
            "este valor se ha retirado de la lista",
            "dieser Wert wurde aus der Liste entfernt",
            "questo valore è stato tolto dall'elenco",
        ],
        "unknown_record" => [
            "aucune fiche trouvée",
            "no record found",
            "ninguna ficha encontrada",
            "kein Datensatz gefunden",
            "nessuna scheda trovata",
        ],
        "linked_record_archived" => [
            "la fiche visée est archivée",
            "the record it leads to is archived",
            "la ficha de destino está archivada",
            "der verknüpfte Datensatz ist archiviert",
            "la scheda collegata è archiviata",
        ],
        // The rules of the company, in its own words.
        "refused_by_rules" if has("rules") => ["{said}"; 5],
        "refused_by_rules" => [
            "refusée par une règle de l'entreprise",
            "refused by a rule of the company",
            "rechazada por una regla de la empresa",
            "durch eine Regel des Unternehmens abgelehnt",
            "rifiutata da una regola della società",
        ],
        "unsaved" => [
            "cette ligne n'a pas pu être enregistrée",
            "this row could not be saved",
            "esta fila no se ha podido guardar",
            "diese Zeile konnte nicht gespeichert werden",
            "non è stato possibile salvare questa riga",
        ],
        _ => [
            "cette valeur est refusée",
            "this value is refused",
            "este valor se ha rechazado",
            "dieser Wert wird abgelehnt",
            "questo valore è rifiutato",
        ],
    };
    let mut text = match language {
        Language::Fr => texts[0],
        Language::En => texts[1],
        Language::Es => texts[2],
        Language::De => texts[3],
        Language::It => texts[4],
    }
    .to_owned();
    // What people typed comes last: it is never read as a place to fill.
    for key in ["number", "min", "max"] {
        text = text.replace(&format!("{{{key}}}"), &said(key));
    }
    let records = list("records").filter_map(|one| one.get("name")?.as_str());
    let records = records.collect::<Vec<_>>().join(", ");
    let records = match (records.is_empty(), language) {
        (true, _) => String::new(),
        (false, Language::Fr) => format!(" : {records}"),
        (false, _) => format!(": {records}"),
    };
    let guard = refusal.get("guard").map(named).unwrap_or_default();
    let messages = refusal.get("messages").map(named).unwrap_or_default();
    let said_by_rules = list("rules").filter_map(|rule| rule.get("message").map(named));
    let filled = [
        ("said", said_by_rules.collect::<Vec<_>>().join(". ")),
        ("rules", names("rules")),
        ("records", records),
        ("record", name("record")),
        ("fields", names("fields")),
        ("guard", guard),
        ("messages", messages),
        ("example", said("example")),
        ("value", said("value")),
    ];
    fill(&text, &filled)
}

/// Each place once: what is put there is not read again.
fn fill(text: &str, values: &[(&str, String)]) -> String {
    let mut filled = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        filled.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.find('}').unwrap_or(rest.len() - 1);
        let value = values.iter().find(|(key, _)| *key == &rest[1..end]);
        filled.push_str(value.map_or("", |(_, value)| value));
        rest = &rest[end + 1..];
    }
    filled + rest
}

/// A field without a value.
pub fn required(column: &str) -> Problem {
    Problem::new(Some(column), Common::Required)
}

/// What stays once what the rows held is no longer kept.
pub const FORGET: &str = "(SELECT jsonb_agg(jsonb_build_object(
    'column', p -> 'column',
    'refusal', jsonb_build_object('reason', p -> 'refusal' -> 'reason')))
    FROM jsonb_array_elements(problems) p)";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_problem_is_told_in_each_language() {
        let value = "31/02/2026".to_owned();
        let date = Problem::new(Some("Date"), Wrong::NotADate { value });
        assert_eq!(
            date.text(Language::Fr),
            "Date : « 31/02/2026 » n'est pas une date"
        );
        assert_eq!(date.text(Language::En), "Date: “31/02/2026” is not a date");
        let same = Problem::new(None, Wrong::SameRow { number: 4 });
        assert_eq!(
            same.text(Language::Fr),
            "Même fiche que la ligne 4 du fichier"
        );
        assert_eq!(same.reason(), "same_row");
        let unknown = Problem::new(None, json!({ "reason": "anything" }));
        assert_eq!(unknown.text(Language::En), "This value is refused");
    }

    #[test]
    fn the_rules_of_the_company_speak_for_themselves() {
        let rule = |text| json!({ "key": "k", "message": { "fr": text } });
        let rules = [rule("Client bloqué."), rule("Voir avec Claire.")];
        let refused = Problem::new(
            None,
            json!({ "reason": "refused_by_rules", "rules": rules }),
        );
        assert_eq!(
            refused.text(Language::Fr),
            "Client bloqué. Voir avec Claire"
        );
        // Once what it said is no longer kept.
        let later = Problem::new(None, json!({ "reason": "refused_by_rules" }));
        assert_eq!(
            later.text(Language::Fr),
            "Refusée par une règle de l'entreprise"
        );
    }

    #[test]
    fn what_someone_typed_is_never_a_place_to_fill() {
        let value = "{number} {record}".to_owned();
        let word = Problem::new(None, Wrong::UnknownWord { value });
        assert_eq!(
            word.text(Language::En),
            "“{number} {record}” is not in the list"
        );
    }

    #[test]
    fn two_records_are_named_when_they_are_seen() {
        let rules = ["Référence", "Nom"].map(Labels::in_every_language).to_vec();
        let record = |name: &str| Record {
            id: Uuid::nil(),
            name: name.to_owned(),
        };
        let records = vec![record("Chaise"), record("Table")];
        let seen = Problem::new(
            None,
            Wrong::TwoRecords {
                rules: rules.clone(),
                records,
            },
        );
        assert_eq!(
            seen.text(Language::Fr),
            "Correspond à deux fiches différentes, par les règles « Référence, Nom » : Chaise, Table"
        );
        let records = Vec::new();
        let hidden = Problem::new(None, Wrong::TwoRecords { rules, records });
        assert!(hidden.text(Language::Fr).ends_with("« Référence, Nom »"));
    }
}
