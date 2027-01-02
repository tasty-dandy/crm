//! What a program does with the norms of the tenant: the same as in their grid. Those of the CRM
//! are only there to be chosen.

use std::collections::HashSet;

use crm_kernel::actions::Action;
use crm_kernel::building::{Built, Form, Site};
use crm_kernel::culture::{self, Labels, Language, Names};
use crm_kernel::deeds::Deed;
use crm_kernel::elements::{self, Detail, Element, Kind as Of};
use crm_kernel::parameters::{Parameter, ParameterKind};
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::views::{Column, Kind as Told};
use crm_kernel::{Error, Reason as Common, Result, TenantTx};
use serde::Serialize;
use serde_json::{Map, Value, json};
use ts_rs::TS;
use uuid::Uuid;

use crate::agreeing::{check_confirmed, confirmed, naming, together};
use crate::building::{LABELS, is_open, labels_told, texts};
use crate::event_building::{USED_BY, users};
use crate::norms::{self, NORM, NORMS, NormInput, NormUpdate};
use crate::rules::{self, Norm};
use crate::{Reason, Table, WRITE, asked, keys, links, menus, own, store};

/// What can be done with a norm: the buttons of its grid, and what a program is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum NormDeed {
    Add,
    Change,
    Delete,
}

impl NormDeed {
    pub const fn names(self) -> Names {
        match self {
            Self::Add => ADD,
            Self::Change => CHANGE,
            Self::Delete => DELETION,
        }
    }
}

/// The same for each norm of the tenant.
pub async fn actions(tx: &mut TenantTx) -> Result<Vec<Action<NormDeed>>> {
    let lock = menus::Locks::of(tx).await?.fields;
    let all = [NormDeed::Add, NormDeed::Change, NormDeed::Delete];
    let all = all.map(|one| Action::new(one, one.names(), lock.as_ref()));
    Ok(all.into())
}

const ADD_NORM: &str = "add_norm";
const UPDATE: &str = "update";
const TRY: &str = "try";
const DELETE: &str = "delete";

const KEY: &str = "key";
const PATTERN: &str = "pattern";
const EXAMPLE: &str = "example";
const MESSAGES: &str = "messages";
const VALUE: &str = "value";

const ADD: Names = Names::new(
    "Créer la norme",
    "Create the format",
    "Crear la norma",
    "Norm anlegen",
    "Crea la norma",
);
const CHANGE: Names = Names::new(
    "Changer la norme",
    "Change the format",
    "Cambiar la norma",
    "Norm ändern",
    "Cambia la norma",
);
const DELETION: Names = Names::new(
    "Supprimer la norme",
    "Delete the format",
    "Eliminar la norma",
    "Norm löschen",
    "Elimina la norma",
);
const TRIAL: Names = Names::new("Essayer", "Try", "Probar", "Ausprobieren", "Prova");
const PATTERN_NAMES: Names = Names::new("Regex", "Regex", "Regex", "Regex", "Regex");
const PATTERN_HELP: Names = Names::new(
    "Toute la valeur doit la respecter.",
    "The whole value must match it.",
    "El valor completo debe respetarla.",
    "Der ganze Wert muss ihr entsprechen.",
    "L'intero valore deve rispettarla.",
);
const EXAMPLE_NAMES: Names = Names::new(
    "Exemple juste",
    "Correct example",
    "Ejemplo correcto",
    "Richtiges Beispiel",
    "Esempio corretto",
);
const MESSAGE: Names = Names::new("Message", "Message", "Mensaje", "Meldung", "Messaggio");
const MESSAGE_HELP: Names = Names::new(
    "Affiché quand la valeur est refusée.",
    "Shown when the value is refused.",
    "Se muestra cuando se rechaza el valor.",
    "Erscheint, wenn der Wert abgelehnt wird.",
    "Mostrato quando il valore è rifiutato.",
);
const A_VALUE: Names = Names::new("Une valeur", "A value", "Un valor", "Ein Wert", "Un valore");
const ACCEPTED: Names = Names::new(
    "Acceptée",
    "Accepted",
    "Aceptado",
    "Angenommen",
    "Accettato",
);
/// `{message}`: in the words of whoever wrote the norm.
const REFUSED: Names = Names::new(
    "Refusée : {message} Exemple : {example}",
    "Refused: {message} Example: {example}",
    "Rechazado: {message} Ejemplo: {example}",
    "Abgelehnt: {message} Beispiel: {example}",
    "Rifiutato: {message} Esempio: {example}",
);
const UNUSED: Names = Names::new(
    "Aucun champ ne l'utilise.",
    "No field uses it.",
    "Ningún campo la usa.",
    "Kein Feld verwendet sie.",
    "Nessun campo la usa.",
);
const SHARED: Names = Names::new(
    "Changer la règle vaut pour tous les champs qui l'utilisent : {names}. Rien n'est bloqué : seule une valeur qu'on change est vérifiée.",
    "Changing the rule applies to every field that uses it: {names}. Nothing is blocked: only a value that someone changes is checked.",
    "Cambiar la regla afecta a todos los campos que la usan: {names}. Nada está bloqueado: solo se comprueba un valor cuando se cambia.",
    "Eine geänderte Regel gilt für alle Felder, die sie verwenden: {names}. Nichts ist gesperrt: Nur ein Wert, den jemand ändert, wird geprüft.",
    "Cambiare la regola vale per tutti i campi che la usano: {names}. Nulla è bloccato: si verifica solo un valore che viene modificato.",
);
const NO_LONGER: Names = Names::new(
    "Fiches qui ne la respecteraient plus : {count}.",
    "Records that would no longer respect it: {count}.",
    "Fichas que ya no la respetarían: {count}.",
    "Einträge, die ihr nicht mehr entsprechen würden: {count}.",
    "Schede che non la rispetterebbero più: {count}.",
);
/// When there was no time to look at all of them.
const NO_LONGER_AT_LEAST: Names = Names::new(
    "Fiches qui ne la respecteraient plus : au moins {count}.",
    "Records that would no longer respect it: at least {count}.",
    "Fichas que ya no la respetarían: al menos {count}.",
    "Einträge, die ihr nicht mehr entsprechen würden: mindestens {count}.",
    "Schede che non la rispetterebbero più: almeno {count}.",
);

type Given = Map<String, Value>;

fn text<'a>(given: &'a Given, name: &str) -> Option<&'a str> {
    let text = given.get(name)?.as_str()?.trim();
    (!text.is_empty()).then_some(text)
}

fn is_norm(site: &Site) -> Option<&Element> {
    match site {
        Site::Element(element) if element.kind == Of::Norm => Some(element),
        _ => None,
    }
}

async fn norm_of(tx: &mut TenantTx, element: &Element) -> Result<Norm> {
    let key = element.key.clone().unwrap_or_default();
    let found = norms::find(tx, &[key]).await?.into_iter().next();
    found.ok_or(Error::NotFound)
}

/// « Dossier (Ticket) ».
fn within(field: &Labels, table: Names) -> Labels {
    let any = || field.iter().map(|(_, name)| name).next();
    Labels::in_each(|language| {
        let name = field.get(language).or_else(any).unwrap_or_default();
        format!("{name} ({})", table.get(language))
    })
}

/// The fields that have it, archived or in a group, then what else does.
async fn used_by(tx: &mut TenantTx, known: &'static [Table], key: &str) -> Result<Vec<Usage>> {
    let properties = store::properties(tx).await?;
    let tables = own::tables(tx, known).await?;
    let fields = properties.fields.iter();
    let fields = fields.filter(|field| field.norm.as_deref() == Some(key));
    let mut all: Vec<_> = fields
        .map(|field| {
            let mut of = tables.iter();
            let of = of.find(|table| properties.values(table, field.id).is_some());
            Usage {
                object: links::FIELD,
                id: field.id,
                labels: of.map_or_else(|| field.labels.clone(), |of| within(&field.labels, of.one)),
            }
        })
        .collect();
    let setting = Setting {
        kind: NORM,
        within: "",
        key,
    };
    all.extend(uses::of(tx, setting).await?);
    Ok(all)
}

pub async fn deeds(tx: &mut TenantTx, known: &'static [Table], site: &Site) -> Result<Vec<Deed>> {
    let lock = menus::Locks::of(tx).await?.fields;
    let is_allowed = tx.context().allows(WRITE);
    let deed = |key: &str, names: Names, off: Option<&Error>| Deed {
        is_allowed,
        off: off.map(|off| Error::conflict(off.told())),
        ..Deed::new(key, names, None)
    };
    if is_open(tx, site).await? {
        return Ok(vec![deed(ADD_NORM, ADD, lock.as_ref())]);
    }
    let Some(element) = is_norm(site) else {
        return Ok(Vec::new());
    };
    let used_by = used_by(tx, known, element.key.as_deref().unwrap_or_default()).await?;
    let used = (!used_by.is_empty()).then(|| Error::conflict(Common::SettingUsed { used_by }));
    Ok(vec![
        deed(UPDATE, CHANGE, lock.as_ref()),
        // It changes nothing.
        deed(TRY, TRIAL, None),
        deed(DELETE, DELETION, lock.as_ref().or(used.as_ref())),
    ])
}

// ---- What is asked

fn one(key: &str, names: Names) -> Parameter {
    Parameter::new(key, names, asked::GENERAL, ParameterKind::Text)
}

/// The expression, its example and the messages.
fn rule(languages: &[Language]) -> Vec<Parameter> {
    let mut messages = asked::texts(MESSAGES, MESSAGE, languages).into_iter();
    let first = messages.next().map(|message| message.help(MESSAGE_HELP));
    let pattern = one(PATTERN, PATTERN_NAMES).required().help(PATTERN_HELP);
    let all = [pattern, one(EXAMPLE, EXAMPLE_NAMES).required()];
    all.into_iter().chain(first).chain(messages).collect()
}

pub async fn form(
    tx: &mut TenantTx,
    known: &'static [Table],
    site: &Site,
    key: &str,
    given: &Given,
) -> Result<Option<Form>> {
    let languages = culture::languages(tx).await?;
    let form_of = |parameters: Vec<Parameter>, start, version| {
        Ok(Some(Form {
            groups: asked::groups(&parameters),
            parameters,
            start,
            version,
            ..Form::default()
        }))
    };
    if key == ADD_NORM && matches!(site, Site::Module { .. }) {
        let mut parameters = asked::names(&languages, true);
        parameters.push(asked::key(true));
        parameters.extend(rule(&languages));
        return form_of(parameters, Given::new(), None);
    }
    let Some(element) = is_norm(site) else {
        return Ok(None);
    };
    let norm = norm_of(tx, element).await?;
    let pattern = json!(norm.pattern);
    if key == TRY {
        let value = one(VALUE, A_VALUE).required();
        let parameters = vec![value, one(PATTERN, PATTERN_NAMES).help(PATTERN_HELP)];
        let start = Given::from_iter([(PATTERN.to_owned(), pattern)]);
        return form_of(parameters, start, None);
    }
    let dates = elements::dates(tx, &[(NORMS, norm.id)]).await?;
    let version = Some(dates.version.to_string());
    match key {
        UPDATE => {
            let mut parameters = asked::names(&languages, false);
            parameters.push(asked::key(false));
            parameters.extend(rule(&languages));
            let next = text(given, PATTERN).filter(|next| norm.pattern.as_deref() != Some(*next));
            let all = consequences(tx, known, &norm, next).await?;
            // Another name, or another message, asks for nothing.
            parameters.extend(confirmed(&all).map(|one| Parameter {
                required: next.is_some(),
                ..one
            }));
            let messages = norm.messages.iter().map(|(language, text)| {
                let key = format!("{MESSAGES}.{}", language.code());
                (key, json!(text))
            });
            let mut start: Given = labels_told(&norm.labels).chain(messages).collect();
            start.extend([
                (KEY.to_owned(), json!(norm.key)),
                (PATTERN.to_owned(), pattern),
                (EXAMPLE.to_owned(), json!(norm.example)),
            ]);
            form_of(parameters, start, version)
        }
        DELETE => form_of(Vec::new(), Given::new(), version),
        _ => Ok(None),
    }
}

// ---- What else a change does

/// What someone has to know before the rule is changed, when something has it. `next`: the new
/// one.
async fn consequences(
    tx: &mut TenantTx,
    known: &'static [Table],
    norm: &Norm,
    next: Option<&str>,
) -> Result<Vec<Labels>> {
    let used_by = used_by(tx, known, &norm.key).await?;
    if used_by.is_empty() {
        return Ok(Vec::new());
    }
    let names: Vec<_> = used_by.iter().map(|one| one.labels.clone()).collect();
    let mut all = vec![naming(SHARED, &names)];
    // One that is not right is refused.
    if let Some(next) = next.filter(|next| rules::accepts(next, "").is_ok()) {
        let (count, partial) = leaving(tx, known, norm, next, &used_by).await?;
        let sentence = match partial {
            true => NO_LONGER_AT_LEAST,
            false => NO_LONGER,
        };
        all.push(Labels::in_each(|language| {
            let sentence = sentence.get(language);
            sentence.replace("{count}", &count.to_string())
        }));
    }
    Ok(all)
}

/// How many records respect it now and would not any more, among those that the person can read.
async fn leaving(
    tx: &mut TenantTx,
    known: &'static [Table],
    norm: &Norm,
    next: &str,
    used_by: &[Usage],
) -> Result<(usize, bool)> {
    let next = norm.with_pattern(next);
    let properties = store::properties(tx).await?;
    let mut tables = own::tables(tx, known).await?;
    tables.retain(|table| tx.allows(table.read));
    let mut leaving: HashSet<Uuid> = HashSet::new();
    let mut partial = false;
    for field in used_by.iter().filter(|one| one.object == links::FIELD) {
        let there = tables.iter().copied();
        let there = there.filter(|table| properties.values(table, field.id).is_some());
        let there: Vec<_> = there.collect();
        let (before, _) = store::off_rule(tx, &there, field.id, false).await?;
        let (after, more) = store::off_norm(tx, &there, field.id, false, Some(&next)).await?;
        leaving.extend(after.difference(&before));
        partial |= more;
    }
    Ok((leaving.len(), partial))
}

// ---- Doing it

fn input_of(values: &Given, languages: &[Language]) -> NormUpdate {
    let owned = |name: &str| text(values, name).unwrap_or_default().to_owned();
    NormUpdate {
        labels: texts(values, LABELS, languages),
        pattern: owned(PATTERN),
        example: owned(EXAMPLE),
        messages: texts(values, MESSAGES, languages),
    }
}

/// A right value, or why it is refused.
fn tried(norm: &Norm, value: &str) -> Labels {
    if norm.check(value).is_some() {
        return ACCEPTED.into();
    }
    let any = || norm.messages.iter().map(|(_, text)| text).next();
    Labels::in_each(|language| {
        let message = norm.messages.get(language).or_else(any);
        let told = REFUSED.get(language);
        let told = told.replace("{message}", message.unwrap_or_default());
        told.replace("{example}", &norm.example)
    })
}

pub async fn build(
    tx: &mut TenantTx,
    known: &'static [Table],
    site: &Site,
    key: &str,
    values: &Given,
) -> Result<Option<Built>> {
    if key == ADD_NORM && matches!(site, Site::Module { .. }) {
        let languages = culture::languages(tx).await?;
        let taken: Vec<String> = sqlx::query_scalar("SELECT key FROM schemas.norms")
            .fetch_all(tx.conn())
            .await?;
        let english = text(values, "labels.en").unwrap_or_default();
        let input = input_of(values, &languages);
        let input = NormInput {
            key: Some(keys::of_norm(english, &taken)),
            labels: input.labels,
            pattern: input.pattern,
            example: input.example,
            messages: input.messages,
        };
        return Ok(Some(norms::create(tx, input).await?.id.into()));
    }
    let Some(element) = is_norm(site) else {
        return Ok(None);
    };
    let norm = norm_of(tx, element).await?;
    Ok(Some(match key {
        UPDATE => {
            let input = input_of(values, &Language::ALL);
            let next = Some(input.pattern.as_str());
            let next = next.filter(|next| norm.pattern.as_deref() != Some(*next));
            let all = match next {
                Some(next) => {
                    // A wrong one is refused before anything is asked about it.
                    input.check()?;
                    consequences(tx, known, &norm, Some(next)).await?
                }
                None => Vec::new(),
            };
            if let Some(wrong) = check_confirmed(&all, values) {
                return Ok(Some(wrong));
            }
            norms::change(tx, &norm.key, input).await?;
            Built::Done {
                id: norm.id,
                parts: None,
                note: (!all.is_empty()).then(|| together(&all)),
            }
        }
        TRY => {
            let value = text(values, VALUE).unwrap_or_default();
            let asked = match text(values, PATTERN) {
                Some(pattern) => {
                    let pattern = norms::checked_pattern(pattern)?;
                    // What is wrong in it.
                    rules::accepts(&pattern, value)
                        .map_err(|reason: Reason| Error::invalid(reason).on(PATTERN))?;
                    norm.with_pattern(&pattern)
                }
                None => norm,
            };
            Built::Tried {
                id: asked.id,
                shown: None,
                note: Some(tried(&asked, value)),
            }
        }
        DELETE => {
            norms::delete(tx, &norm.key).await?;
            norm.id.into()
        }
        _ => return Ok(None),
    }))
}

/// What refuses it is told now.
pub async fn confirmation(tx: &mut TenantTx, site: &Site, key: &str) -> Result<Option<Labels>> {
    let (DELETE, Some(element)) = (key, is_norm(site)) else {
        return Ok(None);
    };
    norms::delete(tx, element.key.as_deref().unwrap_or_default()).await?;
    Ok(Some(UNUSED.into()))
}

// ---- Opening one

pub async fn detail(
    tx: &mut TenantTx,
    known: &'static [Table],
    element: &Element,
) -> Result<Detail> {
    let norm = norm_of(tx, element).await?;
    let used_by = used_by(tx, known, &norm.key).await?;
    let values = json!({
        PATTERN: norm.pattern, EXAMPLE: norm.example, MESSAGES: norm.messages,
    });
    Ok(Detail {
        columns: vec![
            Column::new(PATTERN, PATTERN_NAMES, Told::Text),
            Column::new(EXAMPLE, EXAMPLE_NAMES, Told::Text),
            Column::new(MESSAGES, MESSAGE, Told::Labels),
        ],
        values: values.as_object().cloned().unwrap_or_default(),
        sections: vec![users(tx, ("used_by", USED_BY), used_by).await?],
        rows: Vec::new(),
    })
}
