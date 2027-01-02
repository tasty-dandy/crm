//! What a program does with the lists of values of the tenant: they are made with their
//! values at once, and changed by giving back what is different. Nothing that is left out
//! is taken away.

use std::collections::{HashMap, HashSet};

use crm_kernel::building::{Built, Form, Parts, Site, Wrong};
use crm_kernel::culture::{self, Labels, Language, Names};
use crm_kernel::elements::{self, Element, Kind};
use crm_kernel::parameters::{Parameter, ParameterKind};
use crm_kernel::{Error, Reason as Common, Result, TenantTx};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::building::{LABELS, labels_told, point, texts};
use crate::lists::{self, Asked, LISTS, ListValue, ListValueInput, ListValueUpdate, Tree, VALUES};
use crate::model::ListInput;
use crate::{Reason, asked, keys};

const ADD_LIST: &str = "add_list";
const UPDATE: &str = "update";
const ADD_VALUES: &str = "add_values";
const WITHDRAW: &str = "withdraw";
const PUT_BACK: &str = "put_back";

const LINES: &str = "values";
const KEY: &str = "key";
const PARENT: &str = "parent";
const BEFORE: &str = "before";

type Given = Map<String, Value>;

const VALUES_NAMES: Names = Names::new("Valeurs", "Values", "Valores", "Werte", "Valori");
const LINES_HELP: Names = Names::new(
    "Dans l'ordre voulu. Une valeur se reconnaît à sa clé ; sans clé connue, elle est ajoutée. Une valeur absente est gardée : la retirer est une action de cette valeur.",
    "In the order wanted. A value is known by its key; without a known key, it is added. One that is left out is kept: withdrawing it is an action of this value.",
    "En el orden deseado. Un valor se reconoce por su clave; sin clave conocida, se añade. Un valor ausente se conserva: retirarlo es una acción de ese valor.",
    "In der gewünschten Reihenfolge. Ein Wert wird an seinem Schlüssel erkannt; ohne bekannten Schlüssel wird er hinzugefügt. Ein fehlender Wert bleibt: Zurückziehen ist eine Aktion dieses Werts.",
    "Nell'ordine voluto. Un valore si riconosce dalla chiave; senza una chiave nota, viene aggiunto. Un valore assente resta: ritirarlo è un'azione di quel valore.",
);
const KEY_NAMES: Names = Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave");
const KEY_HELP: Names = Names::new(
    "Pour une nouvelle valeur, elle est créée à partir du nom en anglais si elle n'est pas donnée.",
    "For a new value, it is made from the English name when it is not given.",
    "Para un valor nuevo, se crea a partir del nombre en inglés si no se indica.",
    "Bei einem neuen Wert wird er aus dem englischen Namen gebildet, wenn er fehlt.",
    "Per un nuovo valore, viene creata dal nome in inglese se non è indicata.",
);
const PARENT_NAMES: Names = Names::new(
    "Fait partie de",
    "Part of",
    "Forma parte de",
    "Teil von",
    "Fa parte di",
);
const PARENT_HELP: Names = Names::new(
    "Seulement avec une hiérarchie : clé de la valeur qui la contient, connue ou donnée ici.",
    "Only with a hierarchy: key of the value that contains it, known or given here.",
    "Solo con una jerarquía: clave del valor que lo contiene, conocida o indicada aquí.",
    "Nur mit einer Hierarchie: Schlüssel des Werts, zu dem er gehört, bekannt oder hier angegeben.",
    "Solo con una gerarchia: chiave del valore che lo contiene, nota o indicata qui.",
);
const BEFORE_NAMES: Names = Names::new("Avant", "Before", "Antes de", "Vor", "Prima di");
const BEFORE_HELP: Names = Names::new(
    "Clé de la valeur qui la suit, au même niveau. Sans elle, à la fin.",
    "Key of the value that follows it, at the same level. Without any, at the end.",
    "Clave del valor que le sigue, en el mismo nivel. Sin ella, al final.",
    "Schlüssel des Werts, der auf ihn folgt, auf derselben Ebene. Ohne ihn am Ende.",
    "Chiave del valore che lo segue, allo stesso livello. Senza, alla fine.",
);

const OFFERED_NO_MORE: Names = Names::new(
    "Elle ne sera plus proposée, et pourra être remise.",
    "It will not be offered any more, and can be put back.",
    "Ya no se propondrá, y podrá reponerse.",
    "Er wird nicht mehr angeboten und kann wieder aufgenommen werden.",
    "Non sarà più proposto, e potrà essere reinserito.",
);
const PARTS_TOO: Names = Names::new(
    "Celles qu'elle contient non plus : {count}.",
    "Nor will those that it contains: {count}.",
    "Tampoco los que contiene: {count}.",
    "Auch die Werte darin nicht: {count}.",
    "Nemmeno quelli che contiene: {count}.",
);
const KEPT_ON: Names = Names::new(
    "Fiches qui l'ont et qui la gardent : {count}.",
    "Records that have it and keep it: {count}.",
    "Fichas que lo tienen y lo conservan: {count}.",
    "Einträge, die ihn haben und behalten: {count}.",
    "Schede che lo hanno e lo conservano: {count}.",
);

fn text<'a>(given: &'a Given, name: &str) -> Option<&'a str> {
    let text = given.get(name)?.as_str()?.trim();
    (!text.is_empty()).then_some(text)
}

fn list_of(element: &Element) -> Asked {
    Asked::of_tenant(element.key.clone().unwrap_or_default())
}

/// What each line asks for.
fn columns(languages: &[Language], tree: bool, placed: bool) -> Vec<Parameter> {
    let text = |key: &str, names| Parameter::new(key, names, asked::GENERAL, ParameterKind::Text);
    let mut all = vec![text(KEY, KEY_NAMES).help(KEY_HELP)];
    // None is required of a value that is known.
    all.extend(
        (asked::names(languages, true).into_iter()).map(|one| Parameter {
            required: false,
            ..one
        }),
    );
    all.extend(tree.then(|| text(PARENT, PARENT_NAMES).help(PARENT_HELP)));
    all.extend(placed.then(|| text(BEFORE, BEFORE_NAMES).help(BEFORE_HELP)));
    all
}

fn lines(columns: Vec<Parameter>) -> Parameter {
    Parameter::new(LINES, VALUES_NAMES, asked::GENERAL, ParameterKind::Lines)
        .columns(columns)
        .help(LINES_HELP)
}

async fn known_lists(tx: &mut TenantTx) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar("SELECT key FROM schemas.lists")
        .fetch_all(tx.conn())
        .await?)
}

pub async fn form(
    tx: &mut TenantTx,
    site: &Site,
    key: &str,
    given: &Given,
) -> Result<Option<Form>> {
    let languages = culture::languages(tx).await?;
    let mut start = Given::new();
    let (parameters, version) = match (key, site) {
        (ADD_LIST, Site::Module { .. }) => {
            let mut parameters = asked::for_list(&languages, true);
            parameters.push(lines(columns(&languages, true, false)));
            let taken = known_lists(tx).await?;
            let key = text(given, "labels.en").map(|name| keys::of_list(name, &taken));
            start.insert(KEY.to_owned(), json!(key));
            start.insert("tree".to_owned(), json!(false));
            (parameters, None)
        }
        (UPDATE, Site::Element(list)) if list.kind == Kind::List => {
            let tree = list_of(list).hold(tx).await?;
            let mut parameters = asked::for_list(&languages, false);
            parameters.push(lines(columns(&languages, tree.tree, false)));
            start.insert(KEY.to_owned(), json!(list.key));
            start.extend(labels_told(&list.labels));
            let active = tree.in_order();
            let told = active.iter().map(|value| line_of(&tree, value));
            start.insert(LINES.to_owned(), told.collect());
            let rows = lists::rows_of(tx, list.key.as_deref().unwrap_or_default()).await?;
            let rows = rows.into_iter().map(|id| (VALUES, id));
            let rows: Vec<_> = rows.chain([(LISTS, list.id)]).collect();
            let dates = elements::dates(tx, &rows).await?;
            (parameters, Some(dates.version.to_string()))
        }
        (ADD_VALUES, Site::Element(list)) if list.kind == Kind::List => {
            let tree = list_of(list).hold(tx).await?;
            (
                vec![lines(columns(&languages, tree.tree, true)).required()],
                None,
            )
        }
        (UPDATE, Site::Element(value)) if value.kind == Kind::Value => {
            let (list, tree) = list_with(tx, value).await?;
            let mut parameters = asked::names(&languages, false);
            parameters.push(asked::key(false));
            let more = columns(&languages, tree.tree, true);
            parameters.extend(
                more.into_iter()
                    .filter(|one| one.key == PARENT || one.key == BEFORE),
            );
            start = match line_of(&tree, tree.find(value.id)?) {
                Value::Object(values) => values,
                _ => Given::new(),
            };
            start.insert(BEFORE.to_owned(), json!(next_of(&tree, value.id)));
            let rows = lists::rows_of(tx, &list.key).await?;
            let rows: Vec<_> = rows.into_iter().map(|id| (VALUES, id)).collect();
            let dates = elements::dates(tx, &rows).await?;
            (parameters, Some(dates.version.to_string()))
        }
        (WITHDRAW | PUT_BACK, Site::Element(value)) if value.kind == Kind::Value => {
            return Ok(Some(Form::default()));
        }
        _ => return Ok(None),
    };
    Ok(Some(Form {
        groups: asked::groups(&parameters),
        parameters,
        start,
        version,
        ..Form::default()
    }))
}

/// The list of a value, which nobody else changes any more.
async fn list_with(tx: &mut TenantTx, value: &Element) -> Result<(Asked, Tree)> {
    let list = lists::list_with(tx, value.id)
        .await?
        .ok_or(Error::NotFound)?;
    let list = Asked::of_tenant(list);
    let tree = list.hold(tx).await?;
    Ok((list, tree))
}

/// As a program gives it back.
fn line_of(tree: &Tree, value: &ListValue) -> Value {
    let mut line: Given = labels_told(&value.labels).collect();
    line.insert(KEY.to_owned(), json!(value.key));
    if tree.tree {
        let parent = value.parent_id.and_then(|id| tree.find(id).ok());
        line.insert(PARENT.to_owned(), json!(parent.map(|one| &one.key)));
    }
    Value::Object(line)
}

/// Key of the one that follows it.
fn next_of(tree: &Tree, id: Uuid) -> Option<&str> {
    let parent = tree.find(id).ok()?.parent_id;
    let mut siblings = tree.active(parent).skip_while(|one| one.id != id);
    siblings.nth(1).map(|one| one.key.as_str())
}

pub async fn build(
    tx: &mut TenantTx,
    site: &Site,
    key: &str,
    values: &Given,
) -> Result<Option<Built>> {
    let languages = culture::languages(tx).await?;
    let given: Option<Vec<Given>> = values.get(LINES).and_then(Value::as_array).map(|lines| {
        let lines = lines.iter().filter_map(Value::as_object);
        lines.cloned().collect()
    });
    let given = given.unwrap_or_default();
    Ok(Some(match (key, site) {
        (ADD_LIST, Site::Module { key: module, .. }) => {
            crate::store::lock_structure(tx).await?;
            let supplied = tx.blocks().iter().any(|block| block.key == module);
            let english = text(values, "labels.en").unwrap_or_default();
            let input = ListInput {
                key: Some(keys::of_list(english, &known_lists(tx).await?)),
                labels: texts(values, LABELS, &languages),
                tree: values.get("tree") == Some(&json!(true)),
            };
            let list = lists::create(tx, input, (!supplied).then_some(module)).await?;
            let id = lists::id_of(tx, &list).await?;
            let merged = merge(tx, &Asked::of_tenant(list), &languages, &given, true).await?;
            built(id, merged)
        }
        (UPDATE, Site::Element(list)) if list.kind == Kind::List => {
            crate::store::lock_structure(tx).await?;
            let labels = texts(values, LABELS, &Language::ALL);
            let key = list.key.as_deref().unwrap_or_default();
            let mut wrong = Vec::new();
            if labels != list.labels {
                kept_in(&mut wrong, lists::rename_to(tx, key, labels).await)?;
            }
            let (parts, more) = merge(tx, &list_of(list), &languages, &given, true).await?;
            wrong.extend(more);
            built(list.id, (parts, wrong))
        }
        (ADD_VALUES, Site::Element(list)) if list.kind == Kind::List => {
            let merged = merge(tx, &list_of(list), &languages, &given, false).await?;
            built(list.id, merged)
        }
        (UPDATE, Site::Element(value)) if value.kind == Kind::Value => {
            let (list, tree) = list_with(tx, value).await?;
            let before = tree.find(value.id)?;
            let (key, parent) = (before.key.clone(), before.parent_id);
            let next = next_of(&tree, value.id).map(str::to_owned);
            let mut line = values.clone();
            line.insert(KEY.to_owned(), json!(key));
            let wanted = line.remove(BEFORE);
            set(tx, &list, &tree, &languages, &line).await?;
            let tree = list.hold(tx).await?;
            let is_moved = tree.find(value.id)?.parent_id != parent;
            let wanted = wanted.as_ref().and_then(Value::as_str);
            // Where it was says nothing of where it is now.
            if wanted != next.as_deref() {
                place(tx, &list, &tree, value.id, wanted).await?;
            } else if is_moved {
                place(tx, &list, &tree, value.id, None).await?;
            }
            value.id.into()
        }
        (WITHDRAW | PUT_BACK, Site::Element(value)) if value.kind == Kind::Value => {
            let (list, tree) = list_with(tx, value).await?;
            list.set_archived(tx, &tree, value.id, key == WITHDRAW)
                .await?;
            value.id.into()
        }
        _ => return Ok(None),
    }))
}

pub fn built(id: Uuid, (parts, wrong): (Parts, Vec<Wrong>)) -> Built {
    if wrong.is_empty() {
        Built::Done {
            id,
            parts: Some(parts),
            note: None,
        }
    } else {
        Built::Wrong(wrong)
    }
}

/// Goes on after a refusal that tells its field, to hear about the others.
pub fn kept_in(wrong: &mut Vec<Wrong>, done: Result<()>) -> Result<()> {
    match done {
        Err(error) if error.field().is_some() && error.reason().is_some() => {
            wrong.push(Wrong {
                field: error.field().unwrap_or_default().to_owned(),
                error,
            });
            Ok(())
        }
        done => done,
    }
}

/// What became of a line.
pub enum Became {
    Added(Uuid),
    Changed(Uuid),
    Kept(Uuid),
}

/// Adds and changes what the lines tell. `in_order`: theirs is the one of the values.
/// Everything that is refused is told at once, and then whoever calls undoes it all.
async fn merge(
    tx: &mut TenantTx,
    list: &Asked,
    languages: &[Language],
    lines: &[Given],
    in_order: bool,
) -> Result<(Parts, Vec<Wrong>)> {
    let mut tree = list.hold(tx).await?;
    let mut ids: Vec<Option<Uuid>> = vec![None; lines.len()];
    let (mut added, mut changed) = (HashSet::new(), HashSet::new());
    let (mut wrong, mut seen, mut failed) = (Vec::new(), HashSet::new(), HashSet::new());
    for at in turns(lines, &tree) {
        let line = &lines[at];
        let key = text(line, KEY).map(str::to_owned);
        // It is told once, on the one that contains it.
        if text(line, PARENT).is_some_and(|parent| failed.contains(parent)) {
            failed.extend(key);
            continue;
        }
        point(tx, "SAVEPOINT line").await?;
        let done = match &key {
            Some(key) if !seen.insert(key.clone()) => {
                let reason = Reason::KeyTaken { key: key.clone() };
                Err(Error::conflict(reason).on(KEY))
            }
            _ if in_order => set(tx, list, &tree, languages, line).await,
            _ => add(tx, list, &tree, languages, line).await,
        };
        match done {
            Ok(Became::Added(id)) => {
                added.insert(id);
                ids[at] = Some(id);
            }
            Ok(Became::Changed(id)) => {
                changed.insert(id);
                ids[at] = Some(id);
            }
            Ok(Became::Kept(id)) => ids[at] = Some(id),
            Err(error) if error.reason().is_some() => {
                point(tx, "ROLLBACK TO SAVEPOINT line").await?;
                failed.extend(key);
                wrong.push((at, error));
            }
            Err(error) => return Err(error),
        }
        tree = list.hold(tx).await?;
    }
    wrong.sort_by_key(|(at, _)| *at);
    let wrong = wrong.into_iter().map(|(at, error)| Wrong {
        field: match error.field() {
            Some(field) => format!("{LINES}[{at}].{field}"),
            None => format!("{LINES}[{at}]"),
        },
        error,
    });
    let wrong: Vec<_> = wrong.collect();
    if in_order && wrong.is_empty() {
        let mut siblings: HashMap<Option<Uuid>, Vec<Uuid>> = HashMap::new();
        for id in ids.into_iter().flatten() {
            let parent = tree.find(id)?.parent_id;
            siblings.entry(parent).or_default().push(id);
        }
        for (parent, given) in siblings {
            let now: Vec<Uuid> = tree.active(parent).map(|one| one.id).collect();
            let wanted = sorted(&now, &given);
            changed.extend(moved(&now, &wanted, &added));
            if wanted != now {
                list.put_in_order(tx, &tree, parent, &wanted).await?;
            }
        }
    }
    let mut parts = Parts::default();
    for value in tree.in_order() {
        let among = if added.contains(&value.id) {
            &mut parts.added
        } else if changed.contains(&value.id) {
            &mut parts.changed
        } else {
            &mut parts.kept
        };
        among.push(value.key.clone());
    }
    Ok((parts, wrong))
}

/// In which order to do them: those that are known first, so that a name that one of them
/// gives up is free, and what contains another before it.
fn turns(lines: &[Given], tree: &Tree) -> Vec<usize> {
    let is_known = |at: &usize| {
        let key = text(&lines[*at], KEY);
        key.is_some_and(|key| tree.values.iter().any(|one| one.key == key))
    };
    let (mut waiting, new): (Vec<usize>, Vec<usize>) = (0..lines.len()).partition(is_known);
    waiting.extend(new);
    let mut turns = Vec::with_capacity(lines.len());
    while !waiting.is_empty() {
        let keys: HashSet<&str> = waiting
            .iter()
            .filter_map(|at| text(&lines[*at], KEY))
            .collect();
        let is_ready =
            |at: &usize| !text(&lines[*at], PARENT).is_some_and(|key| keys.contains(key));
        let ready: Vec<usize> = waiting.iter().copied().filter(is_ready).collect();
        // One that contains itself is refused in its turn.
        let ready = if ready.is_empty() {
            vec![waiting[0]]
        } else {
            ready
        };
        waiting.retain(|at| !ready.contains(at));
        turns.extend(ready);
    }
    turns
}

/// All of them, those that were given in their order. Each of the others stays after the one
/// that it followed.
pub fn sorted<T: Clone + PartialEq>(now: &[T], given: &[T]) -> Vec<T> {
    let mut all = given.to_vec();
    let mut last = None;
    for one in now {
        if !given.contains(one) {
            let at = last.and_then(|last| all.iter().position(|one| one == last));
            all.insert(at.map_or(0, |at| at + 1), one.clone());
        }
        last = Some(one);
    }
    all
}

/// Those that are no longer at the same rank among those that were already there.
pub fn moved(now: &[Uuid], wanted: &[Uuid], added: &HashSet<Uuid>) -> Vec<Uuid> {
    let now = now.iter().filter(|id| !added.contains(id));
    let wanted = wanted.iter().filter(|id| !added.contains(id));
    let pairs = now.zip(wanted).filter(|(one, other)| one != other);
    pairs.map(|(_, id)| *id).collect()
}

/// The screen gives the id of the one that contains it, a program its key.
fn at_parent(error: Error) -> Error {
    match error.field() {
        Some("parent_id") => error.on(PARENT),
        _ => error,
    }
}

/// The one that contains it, from its key.
fn parent_of(tree: &Tree, line: &Given) -> Result<Option<Uuid>> {
    let Some(key) = text(line, PARENT) else {
        return Ok(None);
    };
    let found = tree.values.iter().find(|one| one.key == key);
    let found = found.ok_or_else(|| Error::invalid(Reason::UnknownValue).on(PARENT))?;
    Ok(Some(found.id))
}

/// One line: changes the value that has its key, or adds it.
async fn set(
    tx: &mut TenantTx,
    list: &Asked,
    tree: &Tree,
    languages: &[Language],
    line: &Given,
) -> Result<Became> {
    let known = text(line, KEY).and_then(|key| tree.values.iter().find(|one| one.key == key));
    let Some(known) = known.filter(|one| one.archived_at.is_none()) else {
        return add(tx, list, tree, languages, line).await;
    };
    let parent_id = match line.contains_key(PARENT) {
        true => parent_of(tree, line)?,
        false => known.parent_id,
    };
    let names = Language::ALL.into_iter().filter_map(|language| {
        let given = line.get(&format!("{LABELS}.{}", language.code()));
        let name = match given {
            Some(name) => name.as_str(),
            None => known.labels.get(language),
        };
        Some((language, name?.to_owned()))
    });
    let labels: Labels = names.collect();
    if labels == known.labels && parent_id == known.parent_id {
        return Ok(Became::Kept(known.id));
    }
    let id = known.id;
    let input = ListValueUpdate { labels, parent_id };
    list.change(tx, tree, id, input).await.map_err(at_parent)?;
    Ok(Became::Changed(id))
}

async fn add(
    tx: &mut TenantTx,
    list: &Asked,
    tree: &Tree,
    languages: &[Language],
    line: &Given,
) -> Result<Became> {
    let parent_id = parent_of(tree, line)?;
    let labels = texts(line, LABELS, languages);
    let own = languages.first().copied().unwrap_or(Language::En);
    let key = match (text(line, KEY), text(line, "labels.en")) {
        (Some(key), _) => key.to_owned(),
        (None, Some(name)) => {
            let taken: Vec<_> = tree.values.iter().map(|one| one.key.clone()).collect();
            keys::of_value(name, &taken)
        }
        (None, None) => {
            // As on the screen: the name of the company is asked for first.
            labels.validated(LABELS, own)?;
            return Err(Error::invalid(Common::Required).on("labels.en"));
        }
    };
    let input = ListValueInput {
        key: Some(key),
        labels,
        parent_id,
    };
    let id = list.add(tx, tree, input).await.map_err(at_parent)?;
    if let Some(next) = text(line, BEFORE) {
        let tree = list.hold(tx).await?;
        place(tx, list, &tree, id, Some(next)).await?;
    }
    Ok(Became::Added(id))
}

/// Puts a value before the one that has this key, or at the end.
async fn place(
    tx: &mut TenantTx,
    list: &Asked,
    tree: &Tree,
    id: Uuid,
    next: Option<&str>,
) -> Result<()> {
    let parent = tree.find(id)?.parent_id;
    let now: Vec<Uuid> = tree.active(parent).map(|one| one.id).collect();
    let mut wanted: Vec<Uuid> = now.iter().copied().filter(|one| *one != id).collect();
    let at = match next {
        None => wanted.len(),
        Some(next) => {
            let found = tree.active(parent).find(|one| one.key == next);
            let found = found.and_then(|found| wanted.iter().position(|one| *one == found.id));
            found.ok_or_else(|| Error::invalid(Reason::UnknownValue).on(BEFORE))?
        }
    };
    wanted.insert(at, id);
    if wanted != now {
        list.put_in_order(tx, tree, parent, &wanted).await?;
    }
    Ok(())
}

/// What the screen tells before a value is withdrawn.
pub async fn confirmation(tx: &mut TenantTx, site: &Site, key: &str) -> Result<Option<Labels>> {
    let (WITHDRAW, Site::Element(value)) = (key, site) else {
        return Ok(None);
    };
    let (list, tree) = list_with(tx, value).await?;
    let parts = tree.below(value.id);
    let uses = lists::used(tx, &list.key).await?;
    let records: i64 = uses
        .get(&value.id)
        .map_or(0, |uses| uses.iter().map(|one| one.with_parts).sum());
    Ok(Some(Labels::in_each(|language| {
        let mut texts = vec![OFFERED_NO_MORE.get(language).to_owned()];
        let counted = |text: Names, count: String| text.get(language).replace("{count}", &count);
        if parts > 0 {
            texts.push(counted(PARTS_TOO, parts.to_string()));
        }
        texts.push(counted(KEPT_ON, records.to_string()));
        texts.join(" ")
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids<const N: usize>(all: [u128; N]) -> Vec<Uuid> {
        all.map(Uuid::from_u128).to_vec()
    }

    #[test]
    fn what_is_not_given_stays_after_what_it_followed() {
        let now = ids([1, 2, 3, 4]);
        assert_eq!(sorted(&now, &ids([4, 1, 2, 3])), ids([4, 1, 2, 3]));
        // One that is new is last in the list, and first in what was given.
        assert_eq!(sorted(&now, &ids([4, 1])), ids([4, 1, 2, 3]));
        assert_eq!(sorted(&now, &[]), now);
        assert_eq!(sorted(&now, &ids([3, 2])), ids([1, 3, 4, 2]));
    }

    #[test]
    fn only_those_that_change_rank_are_moved() {
        let added = HashSet::from([Uuid::from_u128(4)]);
        assert!(moved(&ids([1, 2, 4]), &ids([4, 1, 2]), &added).is_empty());
        assert_eq!(
            moved(&ids([1, 2, 3, 4]), &ids([1, 3, 2, 4]), &added),
            ids([3, 2])
        );
    }

    #[test]
    fn what_contains_another_comes_first() {
        let line = |key: &str, parent: Option<&str>| match json!({ "key": key, "parent": parent }) {
            Value::Object(line) => line,
            _ => Given::new(),
        };
        let lines = [line("c", Some("b")), line("b", Some("a")), line("a", None)];
        let tree = Tree {
            tree: true,
            values: Vec::new(),
        };
        assert_eq!(turns(&lines, &tree), [2, 1, 0]);
        // It never ends otherwise.
        let lines = [line("a", Some("b")), line("b", Some("a"))];
        assert_eq!(turns(&lines, &tree).len(), 2);
    }
}
