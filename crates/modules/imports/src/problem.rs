//! What is wrong with a row. Codes for the programs and, for people, the only sentences that
//! the server writes here: the same ones are in the file of the refused rows, on the screen and
//! in the answers of the API.

use std::collections::HashMap;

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
    /// An e-mail that is of no active member of the company.
    UnknownMember {
        value: String,
    },
    UnknownTeam {
        value: String,
    },
    SeveralTeams {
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
    /// An account already has several of this type: nobody can say which one the file is about.
    SeveralAddresses,
    /// When a row is tried again: what it has is older than what the record has now.
    ChangedSinceFile {
        record: Option<Record>,
    },
    /// The record that someone chose for a row that looks like it.
    ChangedSinceChoice {
        record: Option<Record>,
    },
    /// The row looks like a record, and someone said not to import it.
    LeftOut,
    /// When an import is undone.
    ChangedSince,
}

#[derive(Clone, Debug, Serialize)]
pub struct Record {
    pub id: Uuid,
    pub name: String,
}

/// Of the cells whose words an import can learn.
pub const WORDS: [&str; 3] = ["unknown_word", "withdrawn_word", "not_yes_or_no"];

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

    /// Without the column: « Jardin » n'est pas dans la liste.
    pub fn why(&self, language: Language) -> String {
        capital(&sentence(&self.refusal, language))
    }

    /// What the cell had, when it is a word that someone can explain.
    pub fn word(&self) -> Option<&str> {
        if !WORDS.contains(&self.reason()) {
            return None;
        }
        self.refusal.get("value")?.as_str()
    }

    /// The records that it is about, each with what has its properties: `None` for the object
    /// of the import.
    pub fn records(&self) -> impl Iterator<Item = (Option<&str>, Uuid)> {
        let many = self.refusal.get("records").and_then(Value::as_array);
        let many = many.into_iter().flatten();
        many.chain(self.refusal.get("record")).filter_map(|one| {
            let id = one.get("id")?.as_str()?.parse().ok()?;
            Some((one.get("target").and_then(Value::as_str), id))
        })
    }

    /// Without the records that whoever reads it does not see. `seen`: the name that the others
    /// have now.
    pub fn without_hidden(&mut self, seen: &HashMap<Uuid, String>) {
        let name = |one: &mut Value| {
            let id = one.get("id").and_then(Value::as_str);
            let name = id.and_then(|id| seen.get(&id.parse().ok()?));
            match name {
                Some(name) => {
                    one["name"] = name.as_str().into();
                    true
                }
                None => false,
            }
        };
        if let Some(Value::Array(records)) = self.refusal.get_mut("records") {
            records.retain_mut(name);
        }
        if let Some(record) = self.refusal.get_mut("record")
            && !name(record)
        {
            *record = Value::Null;
        }
    }

    /// Without what the cell had, for whoever does not see its column.
    pub fn without_value(&mut self) {
        self.refusal.retain(|key, _| key == "reason");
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
        // All that is known of them, for many rows at once or once it is no longer kept.
        "not_a_date" if !has("value") => [
            "date fausse",
            "not a date",
            "fecha incorrecta",
            "kein Datum",
            "data errata",
        ],
        "not_a_number" if !has("value") => [
            "nombre faux",
            "not a number",
            "número incorrecto",
            "keine Zahl",
            "numero errato",
        ],
        "not_yes_or_no" if !has("value") => [
            "ni oui ni non",
            "neither yes nor no",
            "ni sí ni no",
            "weder Ja noch Nein",
            "né sì né no",
        ],
        "unknown_word" if !has("value") => [
            "valeur inconnue",
            "unknown value",
            "valor desconocido",
            "unbekannter Wert",
            "valore sconosciuto",
        ],
        "withdrawn_word" if !has("value") => [
            "valeur retirée de la liste",
            "value removed from the list",
            "valor retirado de la lista",
            "aus der Liste entfernter Wert",
            "valore tolto dall'elenco",
        ],
        "no_record" if !has("value") => [
            "aucune fiche trouvée",
            "no record found",
            "ninguna ficha encontrada",
            "kein Datensatz gefunden",
            "nessuna scheda trovata",
        ],
        "several_records" if !has("value") => [
            "plusieurs fiches trouvées",
            "several records found",
            "varias fichas encontradas",
            "mehrere Datensätze gefunden",
            "più schede trovate",
        ],
        "unknown_member" if !has("value") => [
            "personne inconnue, ou sans accès à l'entreprise",
            "unknown person, or without access to the company",
            "persona desconocida, o sin acceso a la empresa",
            "unbekannte Person, oder ohne Zugang zum Unternehmen",
            "persona sconosciuta, o senza accesso all'azienda",
        ],
        "unknown_team" if !has("value") => [
            "équipe inconnue",
            "unknown team",
            "equipo desconocido",
            "unbekanntes Team",
            "team sconosciuto",
        ],
        "several_teams" if !has("value") => [
            "plusieurs équipes trouvées",
            "several teams found",
            "varios equipos encontrados",
            "mehrere Teams gefunden",
            "più team trovati",
        ],
        "not_in_team" => [
            "cette personne n'est pas dans l'équipe de ce champ",
            "this person is not in the team of this field",
            "esta persona no está en el equipo de este campo",
            "diese Person ist nicht im Team dieses Feldes",
            "questa persona non è nel team di questo campo",
        ],
        "formula_failed" if !has("value") => [
            "formule en erreur",
            "failed formula",
            "fórmula con error",
            "fehlerhafte Formel",
            "formula in errore",
        ],
        "several_addresses" => [
            "ce compte a déjà plusieurs adresses de ce type",
            "this account already has several addresses of this type",
            "esta cuenta ya tiene varias direcciones de este tipo",
            "diese Firma hat bereits mehrere Adressen dieser Art",
            "questa azienda ha già più indirizzi di questo tipo",
        ],
        "same_row" if !has("number") => [
            "même fiche qu'une autre ligne du fichier",
            "same record as another row of the file",
            "misma ficha que otra fila del archivo",
            "derselbe Datensatz wie in einer anderen Zeile der Datei",
            "stessa scheda di un'altra riga del file",
        ],
        "two_records" if !has("rules") => [
            "correspond à deux fiches différentes",
            "matches two different records",
            "corresponde a dos fichas distintas",
            "entspricht zwei verschiedenen Datensätzen",
            "corrisponde a due schede diverse",
        ],
        "too_long" if !has("max") => [
            "texte trop long",
            "text too long",
            "texto demasiado largo",
            "Text zu lang",
            "testo troppo lungo",
        ],
        "off_norm" | "off_format" if !has("example") => [
            "forme inattendue",
            "not written as expected",
            "forma inesperada",
            "unerwartete Form",
            "forma inattesa",
        ],
        "number_out_of_range" | "date_out_of_range" if !has("min") && !has("max") => [
            "hors des limites",
            "out of range",
            "fuera de los límites",
            "außerhalb der Grenzen",
            "fuori dai limiti",
        ],
        "duplicate" if !has("fields") => [
            "une autre fiche est déjà la même",
            "another record is already the same",
            "otra ficha ya es la misma",
            "ein anderer Datensatz ist bereits derselbe",
            "un'altra scheda è già la stessa",
        ],
        "linked_record_off_guard" if !has("guard") => [
            "la fiche visée ne remplit pas les conditions",
            "the record it leads to does not meet the conditions",
            "la ficha de destino no cumple las condiciones",
            "der verknüpfte Datensatz erfüllt die Bedingungen nicht",
            "la scheda collegata non soddisfa le condizioni",
        ],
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
        "unknown_member" => [
            "aucun membre actif de l'entreprise n'a l'adresse e-mail « {value} »",
            "no active member of the company has the e-mail address “{value}”",
            "ningún miembro activo de la empresa tiene el correo electrónico «{value}»",
            "kein aktives Mitglied des Unternehmens hat die E-Mail-Adresse „{value}“",
            "nessun membro attivo dell'azienda ha l'indirizzo e-mail «{value}»",
        ],
        "unknown_team" => [
            "aucune équipe ne s'appelle « {value} »",
            "no team is called “{value}”",
            "ningún equipo se llama «{value}»",
            "kein Team heißt „{value}“",
            "nessun team si chiama «{value}»",
        ],
        "several_teams" => [
            "plusieurs équipes s'appellent « {value} »",
            "several teams are called “{value}”",
            "varios equipos se llaman «{value}»",
            "mehrere Teams heißen „{value}“",
            "più team si chiamano «{value}»",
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
        "changed_since_file" if has("record") => [
            "la fiche « {record} » a changé depuis ce fichier",
            "the record “{record}” has changed since this file",
            "la ficha «{record}» ha cambiado desde este archivo",
            "der Datensatz „{record}“ wurde seit dieser Datei geändert",
            "la scheda «{record}» è cambiata dopo questo file",
        ],
        "changed_since_file" => [
            "cette fiche a changé depuis ce fichier",
            "this record has changed since this file",
            "esta ficha ha cambiado desde este archivo",
            "dieser Datensatz wurde seit dieser Datei geändert",
            "questa scheda è cambiata dopo questo file",
        ],
        "changed_since_choice" if has("record") => [
            "la fiche « {record} », que vous aviez choisie, a changé depuis",
            "the record “{record}” that you had chosen has changed since",
            "la ficha «{record}», que usted había elegido, ha cambiado desde entonces",
            "der von Ihnen gewählte Datensatz „{record}“ wurde seitdem geändert",
            "la scheda «{record}», che aveva scelto, è cambiata da allora",
        ],
        "changed_since_choice" => [
            "la fiche que vous aviez choisie a changé depuis",
            "the record that you had chosen has changed since",
            "la ficha que usted había elegido ha cambiado desde entonces",
            "der von Ihnen gewählte Datensatz wurde seitdem geändert",
            "la scheda che aveva scelto è cambiata da allora",
        ],
        "left_out" => [
            "ressemble à une autre fiche, et n'a pas été importée",
            "looks like another record, and was not imported",
            "se parece a otra ficha y no se ha importado",
            "ähnelt einem anderen Datensatz und wurde nicht importiert",
            "somiglia a un'altra scheda e non è stata importata",
        ],
        "changed_since" => [
            "modifiée depuis",
            "changed since",
            "modificada desde entonces",
            "seitdem geändert",
            "modificata da allora",
        ],
        "mask_typed" => [
            "valeur masquée, à remplacer par la valeur entière",
            "masked value, to be replaced by the whole one",
            "valor oculto, hay que sustituirlo por el valor entero",
            "maskierter Wert, bitte durch den ganzen Wert ersetzen",
            "valore mascherato, da sostituire con il valore intero",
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
        "number_taken" if has("record") => [
            "la fiche « {record} » a déjà le numéro {taken}",
            "the record “{record}” already has the number {taken}",
            "la ficha «{record}» ya tiene el número {taken}",
            "der Datensatz „{record}“ hat bereits die Nummer {taken}",
            "la scheda «{record}» ha già il numero {taken}",
        ],
        "number_taken" => [
            "une autre fiche a déjà le numéro {taken}",
            "another record already has the number {taken}",
            "otra ficha ya tiene el número {taken}",
            "ein anderer Datensatz hat bereits die Nummer {taken}",
            "un'altra scheda ha già il numero {taken}",
        ],
        "number_given" => [
            "cette fiche a déjà un numéro, et il ne change pas",
            "this record already has a number, and it does not change",
            "esta ficha ya tiene un número, y no cambia",
            "dieser Datensatz hat bereits eine Nummer, und sie ändert sich nicht",
            "questa scheda ha già un numero, e non cambia",
        ],
        "numbers_taken" => [
            "aucun numéro libre : il faut avancer le compteur",
            "no free number: the counter has to go further",
            "ningún número libre: hay que avanzar el contador",
            "keine freie Nummer: Der Zähler muss vorgestellt werden",
            "nessun numero libero: bisogna far avanzare il contatore",
        ],
        "number_rule_failed" => [
            "la règle ne donne aucun numéro pour cette fiche",
            "the rule gives no number for this record",
            "la regla no da ningún número para esta ficha",
            "die Regel ergibt für diesen Datensatz keine Nummer",
            "la regola non dà alcun numero per questa scheda",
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
        "invalid_email" => [
            "ce n'est pas une adresse e-mail valide",
            "this is not a valid email address",
            "no es una dirección de correo válida",
            "das ist keine gültige E-Mail-Adresse",
            "non è un indirizzo e-mail valido",
        ],
        "unknown_country" => [
            "pays inconnu",
            "unknown country",
            "país desconocido",
            "unbekanntes Land",
            "paese sconosciuto",
        ],
        "group_in_itself" => [
            "un compte ne peut pas être rattaché à lui-même, ni à un compte qui lui est déjà rattaché",
            "an account cannot be under itself, nor under an account that is already under it",
            "una cuenta no puede depender de sí misma, ni de una cuenta que ya depende de ella",
            "eine Firma kann weder sich selbst noch einer ihr bereits untergeordneten Firma untergeordnet sein",
            "un'azienda non può dipendere da sé stessa, né da un'azienda che già dipende da lei",
        ],
        "unknown_record" | "unknown_account" => [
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
        ("taken", said("number")),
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
    fn a_reason_alone_says_nothing_of_a_row() {
        let guarded = [
            "not_a_date",
            "not_a_number",
            "not_yes_or_no",
            "unknown_word",
            "withdrawn_word",
            "no_record",
            "several_records",
            "unknown_member",
            "unknown_team",
            "several_teams",
            "not_in_team",
            "formula_failed",
            "same_row",
            "two_records",
            "archived_record",
            "too_long",
            "off_norm",
            "off_format",
            "number_out_of_range",
            "date_out_of_range",
            "duplicate",
            "linked_record_off_guard",
            "changed_since_file",
            "changed_since_choice",
            "left_out",
            "refused_by_rules",
        ];
        for reason in guarded {
            let alone = Problem::new(Some("A"), json!({ "reason": reason }));
            for language in Language::ALL {
                let text = alone.text(language);
                let left = ["{", "«\u{a0}", "« ", "“”", "„“", "«»", "  "];
                assert!(!left.iter().any(|one| text.contains(one)), "{text}");
                assert!(!text.ends_with([' ', ':']), "{text}");
            }
        }
        let word = Problem::new(Some("Famille"), json!({ "reason": "unknown_word" }));
        assert_eq!(word.text(Language::Fr), "Famille : valeur inconnue");
        assert_eq!(word.why(Language::Fr), "Valeur inconnue");
    }

    #[test]
    fn who_does_not_see_a_record_does_not_read_its_name() {
        let [chair, table] = [1, 2].map(Uuid::from_u128);
        let record = |id, name: &str| Record {
            id,
            name: name.to_owned(),
        };
        let rules = vec![Labels::in_every_language("Référence")];
        let records = vec![record(chair, "Chaise"), record(table, "Table")];
        let mut problem = Problem::new(None, Wrong::TwoRecords { rules, records });
        assert_eq!(problem.records().count(), 2);
        problem.without_hidden(&HashMap::from([(table, "Table basse".to_owned())]));
        let text = problem.text(Language::Fr);
        assert!(text.ends_with(" : Table basse"), "{text}");
        let record = Some(record(chair, "Chaise"));
        let mut archived = Problem::new(None, Wrong::ArchivedRecord { record });
        archived.without_hidden(&HashMap::new());
        assert_eq!(archived.text(Language::Fr), "Cette fiche est archivée");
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
