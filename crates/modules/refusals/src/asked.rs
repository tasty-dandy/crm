//! What a rule asks for: the grid of the screens, and what a program is told.

use crm_guards::Guard;
use crm_kernel::acts::{self, ARCHIVE, CREATE, EDIT, MERGE, RESTORE};
use crm_kernel::culture::{self, Labels, Names};
use crm_kernel::parameters::{Parameter, ParameterChoice, ParameterGroup, ParameterKind};
use crm_kernel::records::{EXTENDED, RecordType, SPECIALIZATIONS};
use crm_kernel::{Result, TenantTx};
use uuid::Uuid;

use crate::store;

pub const ACTION: Names = Names::new("Action", "Action", "Acción", "Aktion", "Azione");
pub const FIELDS: Names = Names::new(
    "Seulement ces champs",
    "Only these fields",
    "Solo estos campos",
    "Nur diese Felder",
    "Solo questi campi",
);
pub const REFUSED_IF: Names = Names::new(
    "Refuser si",
    "Refuse if",
    "Rechazar si",
    "Ablehnen, wenn",
    "Rifiutare se",
);
pub const MESSAGE: Names = Names::new("Message", "Message", "Mensaje", "Meldung", "Messaggio");
pub const ROLES: Names = Names::new(
    "Qui peut passer outre",
    "Who can override it",
    "Quién puede omitirla",
    "Wer sie übergehen darf",
    "Chi può ignorarla",
);

const FIELDS_HELP: Names = Names::new(
    "Vide : tous les champs, et les tables liées.",
    "Empty: all the fields, and the linked tables.",
    "Vacío: todos los campos, y las tablas vinculadas.",
    "Leer: alle Felder und die verknüpften Tabellen.",
    "Vuoto: tutti i campi, e le tabelle collegate.",
);
const GUARD_HELP: Names = Names::new(
    "Un guard sur la fiche. Il regarde toutes les fiches, même celles que la personne ne voit pas.",
    "A guard about the record. It looks at all the records, even those that the person does not see.",
    "Un guard sobre la ficha. Mira todas las fichas, incluso las que la persona no ve.",
    "Ein Guard zum Eintrag. Er prüft alle Einträge, auch die, die die Person nicht sieht.",
    "Un guard sulla scheda. Guarda tutte le schede, anche quelle che la persona non vede.",
);
const MERGE_HELP: Names = Names::new(
    "Un guard sur la fiche, ou un guard qui la compare à une autre fiche : il regarde alors les deux fiches, dans les deux sens. Il regarde toutes les fiches, même celles que la personne ne voit pas.",
    "A guard about the record, or one that compares it with another record: it then looks at both, each way. It looks at all the records, even those that the person does not see.",
    "Un guard sobre la ficha, o uno que la compara con otra ficha: entonces mira las dos, en ambos sentidos. Mira todas las fichas, incluso las que la persona no ve.",
    "Ein Guard zum Eintrag oder einer, der ihn mit einem anderen Eintrag vergleicht: Er prüft dann beide, in beide Richtungen. Er prüft alle Einträge, auch die, die die Person nicht sieht.",
    "Un guard sulla scheda, o uno che la confronta con un'altra scheda: guarda allora entrambe, nei due sensi. Guarda tutte le schede, anche quelle che la persona non vede.",
);
const MESSAGE_HELP: Names = Names::new(
    "Ce que voit la personne. N'y mettez rien qu'elle n'a pas le droit de savoir.",
    "What the person sees. Put nothing there that they are not allowed to know.",
    "Lo que ve la persona. No ponga nada que no tenga derecho a saber.",
    "Was die Person sieht. Schreiben Sie nichts hinein, was sie nicht wissen darf.",
    "Ciò che vede la persona. Non scriva nulla che non abbia il diritto di sapere.",
);
const ROLES_HELP: Names = Names::new(
    "Vide : personne.",
    "Empty: nobody.",
    "Vacío: nadie.",
    "Leer: niemand.",
    "Vuoto: nessuno.",
);

const RULE: &str = "rule";
const EXCEPTION: &str = "exception";

/// How a rule names a property of the record.
pub fn property(key: &str) -> String {
    format!("{EXTENDED}.{key}")
}

/// What can be refused on a type of record.
pub struct Offer {
    /// Keys and names, in the order shown.
    pub actions: Vec<(String, Labels)>,
    pub fields: Vec<(String, Labels)>,
}

fn name_of(action: &str) -> Names {
    match action {
        CREATE => Names::new("Créer", "Create", "Crear", "Anlegen", "Creare"),
        EDIT => Names::new("Modifier", "Edit", "Modificar", "Ändern", "Modificare"),
        ARCHIVE => Names::new(
            "Archiver",
            "Archive",
            "Archivar",
            "Archivieren",
            "Archiviare",
        ),
        RESTORE => Names::new(
            "Restaurer",
            "Restore",
            "Restaurar",
            "Wiederherstellen",
            "Ripristinare",
        ),
        MERGE => Names::new("Fusionner", "Merge", "Fusionar", "Zusammenführen", "Unire"),
        _ => ACTION,
    }
}

impl Offer {
    pub async fn of(tx: &mut TenantTx, record: &RecordType) -> Result<Self> {
        let own = store::OF_ALL.into_iter();
        let mut actions: Vec<_> = own
            .map(|key| (key.to_owned(), name_of(key).into()))
            .collect();
        for (key, button) in store::buttons(tx, record.object.name).await? {
            let names = Labels::in_each(|language| {
                let name = button.get(language).unwrap_or(&key);
                format!("{} « {name} »", BUTTON.get(language))
            });
            actions.push((key, names));
        }
        let (fields, _) = crm_schemas::record_fields(tx, record).await?;
        // What a specialization has is a table of its own.
        let apart = format!("{SPECIALIZATIONS}.");
        let fields = fields.into_iter();
        let fields = fields.filter(|field| !field.key.starts_with(&apart));
        let parts = record.table.parts.iter();
        // What only some rows have changes with them.
        let parts = parts.filter(|part| part.look.host().is_none());
        let parts = parts.map(|part| (acts::part(part.field), part.look.names().into()));
        Ok(Self {
            actions,
            fields: fields
                .map(|field| (field.key, field.labels))
                .chain(parts)
                .collect(),
        })
    }

    pub fn has_action(&self, key: &str) -> bool {
        self.actions.iter().any(|(known, _)| known == key)
    }

    pub fn has_field(&self, key: &str) -> bool {
        self.fields.iter().any(|(known, _)| known == key)
    }
}

const BUTTON: Names = Names::new("Bouton", "Button", "Botón", "Schaltfläche", "Pulsante");

fn choices(all: &[(String, Labels)]) -> Vec<ParameterChoice> {
    let all = all
        .iter()
        .map(|(value, names)| ParameterChoice::new(value.clone(), names.clone()));
    all.collect()
}

/// `action`: the one chosen so far. Only a rule to edit asks for fields.
pub async fn parameters(
    tx: &mut TenantTx,
    object: &str,
    offer: &Offer,
    action: Option<&str>,
    new: bool,
) -> Result<Vec<Parameter>> {
    use ParameterKind::Choice;
    let languages = culture::languages(tx).await?;
    let (mut all, translations): (Vec<_>, Vec<_>) = crm_schemas::asked_names(&languages, new)
        .into_iter()
        .partition(|one| one.group == crm_schemas::GENERAL);
    all.push(
        Parameter::new("action", ACTION, RULE, Choice)
            .required()
            .choices(choices(&offer.actions)),
    );
    if action == Some(EDIT) {
        all.push(
            Parameter::new("fields", FIELDS, RULE, Choice)
                .choices(choices(&offer.fields))
                .help(FIELDS_HELP),
        );
    }
    let guards = crm_guards::all(tx).await?.into_iter();
    let other = action.and_then(|action| store::other(action, object));
    let guards = guards.filter(|guard| {
        guard.object == object && (guard.other.is_none() || guard.other.as_deref() == other)
    });
    let guards = guards.map(|guard| ParameterChoice::new(guard.key, guard.labels));
    all.push(
        Parameter::new("guard", REFUSED_IF, RULE, Choice)
            .required()
            .choices(guards.collect())
            .help(match other {
                Some(_) => MERGE_HELP,
                None => GUARD_HELP,
            }),
    );
    let (messages, translated): (Vec<_>, Vec<_>) =
        crm_schemas::asked_texts("message", MESSAGE, &languages)
            .into_iter()
            .partition(|one| one.group == crm_schemas::GENERAL);
    all.extend(
        messages
            .into_iter()
            .map(|one| Parameter { group: RULE, ..one }.help(MESSAGE_HELP)),
    );
    let roles: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT id, name FROM kernel.roles ORDER BY lower(name), id")
            .fetch_all(tx.conn())
            .await?;
    let roles = roles
        .into_iter()
        .map(|(id, name)| ParameterChoice::new(id.to_string(), Labels::in_each(|_| name.clone())));
    all.push(
        Parameter::new("roles", ROLES, EXCEPTION, Choice)
            .choices(roles.collect())
            .help(ROLES_HELP),
    );
    all.extend(translations.into_iter().chain(translated));
    Ok(all)
}

/// Those of the parameters, in the order shown.
pub fn groups(parameters: &[Parameter]) -> Vec<ParameterGroup> {
    let group = |key, names| ParameterGroup {
        key,
        names,
        help: None,
    };
    let mut all = crm_schemas::asked_groups(parameters);
    let own = [
        group(
            RULE,
            Names::new("Règle", "Rule", "Regla", "Regel", "Regola"),
        ),
        group(
            EXCEPTION,
            Names::new(
                "Exception",
                "Exception",
                "Excepción",
                "Ausnahme",
                "Eccezione",
            ),
        ),
    ];
    let first = 1.min(all.len());
    all.splice(first..first, own);
    all
}

/// What makes the guard refuse, and that nobody could correct any more: the rule would
/// refuse that too.
pub fn stuck(offer: &Offer, action: Option<&str>, fields: &[String], guard: &Guard) -> Vec<Labels> {
    if action != Some(EDIT) {
        return Vec::new();
    }
    let (looked, relations) = guard.looks_at();
    let parts: Vec<_> = relations.into_iter().map(acts::part).collect();
    let all = offer.fields.iter();
    all.filter(|(key, _)| {
        (looked.contains(key.as_str()) || parts.contains(key))
            && (fields.is_empty() || fields.contains(key))
    })
    .map(|(_, names)| names.clone())
    .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use sqlx::types::Json;

    use super::*;

    #[test]
    fn what_could_no_longer_be_corrected_is_told() {
        let offer = Offer {
            actions: Vec::new(),
            fields: ["status", "extended.size", "parts.addresses"]
                .map(|key| (key.to_owned(), Labels::in_each(|_| key.to_owned())))
                .into(),
        };
        let definition = json!({ "matching": "all", "conditions": [
            { "type": "field", "field": "status", "is": "is", "value": "former" },
            { "type": "group", "matching": "any", "conditions": [
                { "type": "related", "relation": "addresses", "quantity": "none",
                  "matching": "all", "conditions": [] } ] } ] });
        let guard = Guard {
            id: Uuid::nil(),
            key: "blocked".to_owned(),
            object: "account".to_owned(),
            other: None,
            labels: Labels::default(),
            definition: Json(serde_json::from_value(definition).unwrap()),
        };
        let stuck = |action, fields: &[&str]| {
            let fields: Vec<_> = fields.iter().map(|one| (*one).to_owned()).collect();
            stuck(&offer, Some(action), &fields, &guard).len()
        };
        assert_eq!(stuck("edit", &[]), 2);
        assert_eq!(stuck("edit", &["status"]), 1);
        assert_eq!(stuck("edit", &["extended.size"]), 0);
        assert_eq!(stuck("archive", &[]), 0);
    }
}
