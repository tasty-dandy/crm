//! What a program does with the modules of the tenant: what the grids of « Modules » ask
//! ([`crate::asked`]), then the same change as theirs.

use crm_kernel::building::{Built, Form, Site};
use crm_kernel::culture::{self, Labels, Language, Names};
use crm_kernel::deeds::Deed;
use crm_kernel::elements::{Element, Kind};
use crm_kernel::events::ObjectType;
use crm_kernel::parameters::Parameter;
use crm_kernel::{Error, Result, SettingAction, SettingChange, TenantTx};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::linked::LINKED;
use crate::lists::Asked;
use crate::menus::{self, AddedField, ModuleAction, Told};
use crate::modules::{self, MODULES, Module, ModuleInput, ModuleUpdate};
use crate::own::OBJECTS;
use crate::reach::{BASE, block_of};
use crate::wholes::Root;
use crate::{
    Reason, Table, asked, business, elements, event_building, field_building, keys, list_building,
    lists, norm_building, own, reference_building, store, table_building, whole_building,
    wholes_routes,
};

const ADD_MODULE: &str = "add_module";
const UPDATE_MODULE: &str = "update_module";
const SEE_RECORDS: &str = "see_records";
const ARCHIVE: &str = "archive";
const RESTORE: &str = "restore";
pub const DELETE: &str = "delete";

pub const LABELS: &str = "labels";
const DESCRIPTIONS: &str = "descriptions";

/// That of this place, unless it is archived or a part of the program.
async fn module_at(tx: &mut TenantTx, site: &Site) -> Result<Option<Module>> {
    let Site::Module { id, .. } = site else {
        return Ok(None);
    };
    let all = modules::every(tx).await?.into_iter();
    let mut all = all.filter(|one| one.archived_at.is_none());
    Ok(all.find(|one| one.id == *id))
}

/// Whether this is a module that is not archived: what the whole company shares is added from
/// any of them.
pub async fn is_open(tx: &mut TenantTx, site: &Site) -> Result<bool> {
    let Site::Module { key, .. } = site else {
        return Ok(false);
    };
    let supplied = tx.blocks().iter().any(|block| block.key == key);
    Ok(supplied || module_at(tx, site).await?.is_some())
}

/// What opens with the right button in the diagram, and nothing else.
pub async fn deeds(tx: &mut TenantTx, known: &'static [Table], site: &Site) -> Result<Vec<Deed>> {
    if let Some(all) = event_building::deeds(tx, site).await? {
        return Ok(all);
    }
    // What takes it away comes last.
    let mut whole = Vec::new();
    let told = match site {
        Site::Modules => {
            let lock = modules::lock(tx).await?;
            vec![ModuleAction::AddModule.told(lock.as_ref())]
        }
        Site::Module { key, .. } => {
            if !is_open(tx, site).await? {
                return whole_building::deeds(tx, site).await;
            }
            let menus = menus::all(tx, known, key).await?;
            whole = menus.whole;
            menus.module
        }
        Site::Element(element) => of_element(tx, known, element).await?,
    };
    let mut all: Vec<_> = told.into_iter().map(deed_of).collect();
    // Only an administrator changes those of the program, and no program is one.
    let is_of_program = matches!(site, Site::Element(one)
        if one.supplied && matches!(one.kind, Kind::List | Kind::Value));
    if is_of_program {
        for deed in &mut all {
            let only_here = || Error::conflict(Reason::OnlyOnScreen);
            deed.off = deed.off.take().or_else(|| Some(only_here()));
        }
    }
    if module_at(tx, site).await?.is_some() {
        all.push(event_building::of_module(tx).await?);
    }
    all.extend(norm_building::deeds(tx, known, site).await?);
    if matches!(site, Site::Element(_)) {
        all.extend(whole_building::deeds(tx, site).await?);
    }
    all.extend(whole.into_iter().map(deed_of));
    Ok(all)
}

/// Those of something that is not archived, where it is changed.
async fn of_element(
    tx: &mut TenantTx,
    known: &'static [Table],
    element: &Element,
) -> Result<Vec<Told>> {
    if element.kind == Kind::Value {
        return of_value(tx, element).await;
    }
    if element.kind == Kind::Reference && element.archived_at.is_none() {
        return Ok(menus::of_reference(&menus::Locks::of(tx).await?));
    }
    let of_data = is_of_data(element.kind);
    // A field is put aside alone: it can be had back.
    let is_field = element.kind == Kind::Field;
    if !of_data || (element.archived_at.is_some() && !is_field) {
        return Ok(Vec::new());
    }
    let Some(table) = elements::table_of(tx, known, element).await? else {
        return Ok(Vec::new());
    };
    if business::is_event(Some(&table)) {
        let locks = menus::Locks::of(tx).await?;
        return Ok(AddedField::default().actions(locks.modules.as_ref()));
    }
    let object = object_with(tx, &table).await?;
    if is_field && object.is_none() {
        // What it is in is archived.
        return Ok(Vec::new());
    }
    let module = object
        .map_or(BASE, |object| block_of(object.name))
        .to_owned();
    let mut menus = menus::all(tx, known, &module).await?;
    let told = match element.kind {
        Kind::Field if element.supplied => Some(menus.supplied_field),
        Kind::Field => menus.fields.remove(&element.id),
        _ => menus.tables.remove(&table),
    };
    Ok(told.unwrap_or_default())
}

/// What is in the diagrams, and can be deleted there. The rest is changed elsewhere.
fn is_of_data(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Object | Kind::LinkedTable | Kind::List | Kind::Field
    )
}

async fn of_value(tx: &mut TenantTx, element: &Element) -> Result<Vec<Told>> {
    let Some(list) = lists::list_with(tx, element.id).await? else {
        return Ok(Vec::new());
    };
    if !lists::is_own(tx, &list).await? {
        return Ok(Vec::new());
    }
    let tree = Asked::of_tenant(list).hold(tx).await?;
    let state = tree.state(tree.find(element.id)?, None);
    let locks = menus::Locks::of(tx).await?;
    Ok(menus::of_value(true, state, &locks))
}

/// The type of record that has this table, or one of whose parts is in it.
async fn object_with(tx: &mut TenantTx, table: &str) -> Result<Option<&'static ObjectType>> {
    let records = tx.records().await?;
    let mut objects = records.iter().map(|record| record.object);
    Ok(objects.find(|object| {
        object.table == table || object.parts.iter().any(|part| part.table == table)
    }))
}

/// What a program can do so far. The rest is told all the same, as it is on the screen.
fn is_built(action: ModuleAction) -> bool {
    action != ModuleAction::AddDuplicateRule
}

/// The same action, for a program.
pub fn deed_of(told: Told) -> Deed {
    let key = json!(told.key).as_str().unwrap_or_default().to_owned();
    let off = told.off.as_ref();
    let is_allowed = off.is_none_or(|off| off["reason"] != "missing_permission");
    let not_yet = || (!is_built(told.key)).then(|| Error::conflict(Reason::OnlyOnScreen));
    Deed {
        is_allowed,
        off: off.map(Error::conflict).or_else(not_yet),
        ..Deed::new(key, told.names, None)
    }
}

pub async fn form(
    tx: &mut TenantTx,
    known: &'static [Table],
    site: &Site,
    key: &str,
    given: &Map<String, Value>,
) -> Result<Option<Form>> {
    match (key, site) {
        (SEE_RECORDS, Site::Element(element)) => {
            let table = elements::table_of(tx, known, element).await?;
            let object = match table {
                Some(table) => object_with(tx, &table).await?,
                None => None,
            };
            Ok(Some(Form {
                records: object.map(|object| object.name.to_owned()),
                ..Form::default()
            }))
        }
        (ARCHIVE | RESTORE | DELETE, Site::Element(element)) if is_of_data(element.kind) => {
            Ok(Some(Form::default()))
        }
        (ADD_MODULE, Site::Modules) => {
            let parameters = asked::for_module(tx, None).await?;
            let english = given.get("labels.en").and_then(Value::as_str);
            let english = english.filter(|name| !name.trim().is_empty());
            let mut start = needs_of(&parameters, &[]);
            start.insert("key".to_owned(), json!(english.map(keys::of_module)));
            Ok(Some(Form {
                groups: asked::groups(&parameters),
                parameters,
                start,
                ..Form::default()
            }))
        }
        (UPDATE_MODULE, Site::Module { .. }) => {
            let Some(module) = module_at(tx, site).await? else {
                return Ok(None);
            };
            let parameters = asked::for_module(tx, Some(&module.key)).await?;
            let mut start = needs_of(&parameters, &module.needs);
            start.insert("key".to_owned(), json!(module.key));
            start.extend(labels_told(&module.labels));
            let descriptions = module.descriptions.iter();
            start.extend(descriptions.map(|(language, text)| {
                (format!("{DESCRIPTIONS}.{}", language.code()), json!(text))
            }));
            let dates = crm_kernel::elements::dates(tx, &[(MODULES, module.id)]).await?;
            Ok(Some(Form {
                groups: asked::groups(&parameters),
                parameters,
                start,
                version: Some(dates.version.to_string()),
                ..Form::default()
            }))
        }
        _ => {
            if let Some(form) = event_building::form(tx, known, site, key, given).await? {
                return Ok(Some(form));
            }
            if let Some(form) = whole_building::form(tx, site, key).await? {
                return Ok(Some(form));
            }
            if let Some(form) = norm_building::form(tx, known, site, key, given).await? {
                return Ok(Some(form));
            }
            if let Some(form) = reference_building::form(tx, site, key).await? {
                return Ok(Some(form));
            }
            if let Some(form) = field_building::form(tx, known, site, key, given).await? {
                return Ok(Some(form));
            }
            if let Some(form) = table_building::form(tx, known, site, key, given).await? {
                return Ok(Some(form));
            }
            list_building::form(tx, site, key, given).await
        }
    }
}

/// The names that something has, as they are given.
pub fn labels_told(labels: &Labels) -> impl Iterator<Item = (String, Value)> {
    let all = labels.iter();
    all.map(|(language, name)| (format!("{LABELS}.{}", language.code()), json!(name)))
}

pub async fn point(tx: &mut TenantTx, sql: &'static str) -> Result<()> {
    sqlx::query(sql).execute(tx.conn()).await?;
    Ok(())
}

/// Whether each module that can be needed is.
fn needs_of(parameters: &[Parameter], needs: &[String]) -> Map<String, Value> {
    let all = parameters
        .iter()
        .filter_map(|one| one.key.strip_prefix("needs."));
    all.map(|key| {
        let is_needed = needs.iter().any(|needed| needed == key);
        (format!("needs.{key}"), json!(is_needed))
    })
    .collect()
}

pub async fn build(
    tx: &mut TenantTx,
    known: &'static [Table],
    site: &Site,
    key: &str,
    values: &Map<String, Value>,
) -> Result<Option<Built>> {
    if let Some(built) = event_building::build(tx, known, site, key, values).await? {
        return Ok(Some(built));
    }
    if let Some(built) = whole_building::build(tx, site, key, values).await? {
        return Ok(Some(built));
    }
    if let Some(built) = norm_building::build(tx, known, site, key, values).await? {
        return Ok(Some(built));
    }
    if let Some(built) = reference_building::build(tx, site, key, values).await? {
        return Ok(Some(built));
    }
    if let Some(built) = list_building::build(tx, site, key, values).await? {
        return Ok(Some(built));
    }
    if let Some(built) = field_building::build(tx, known, site, key, values).await? {
        return Ok(Some(built));
    }
    if let Some(built) = table_building::build(tx, known, site, key, values).await? {
        return Ok(Some(built));
    }
    if let Site::Element(element) = site {
        match key {
            ARCHIVE | RESTORE if element.kind == Kind::Field => {
                let (schema, _) = field_at(tx, element).await?;
                let tables = own::tables(tx, known).await?;
                store::set_field_archived(tx, &tables, schema, element.id, key == ARCHIVE).await?;
            }
            DELETE if is_of_data(element.kind) => {
                if let Lost::Whole(_) = delete(tx, known, element).await? {
                    return Ok(Some(Built::Done {
                        id: element.id,
                        parts: None,
                        note: Some(LATER.into()),
                    }));
                }
            }
            _ => return Ok(None),
        }
        return Ok(Some(element.id.into()));
    }
    let needs = values.iter().filter(|(_, value)| **value == json!(true));
    let needs = needs.filter_map(|(key, _)| Some(key.strip_prefix("needs.")?.to_owned()));
    let mut needs: Vec<String> = needs.collect();
    let descriptions = texts(values, DESCRIPTIONS, &Language::ALL);
    let module = match (key, site) {
        (ADD_MODULE, Site::Modules) => {
            modules::enter(tx).await?;
            // The name in English is always asked for, and only kept by who uses it.
            let languages = culture::languages(tx).await?;
            let english = values.get("labels.en").and_then(Value::as_str);
            let input = ModuleInput {
                key: english.map(keys::of_module).unwrap_or_default(),
                labels: texts(values, LABELS, &languages),
                descriptions,
                needs,
            };
            modules::make(tx, input).await?
        }
        (UPDATE_MODULE, Site::Module { .. }) => {
            let Some(module) = module_at(tx, site).await? else {
                return Ok(None);
            };
            modules::enter(tx).await?;
            // One that is not asked for any more stays, until it is given up on the screen.
            let asked = |needed: &String| values.contains_key(&format!("needs.{needed}"));
            needs.extend(module.needs.iter().filter(|one| !asked(one)).cloned());
            let input = ModuleUpdate {
                labels: texts(values, LABELS, &Language::ALL),
                descriptions,
                needs,
            };
            modules::change(tx, &module.key, input).await?
        }
        _ => return Ok(None),
    };
    Ok(Some(module.id.into()))
}

/// Those given for a name, in each of these languages.
pub fn texts(values: &Map<String, Value>, name: &str, languages: &[Language]) -> Labels {
    let texts = languages.iter().filter_map(|language| {
        let text = values.get(&format!("{name}.{}", language.code()))?;
        Some((*language, text.as_str()?.to_owned()))
    });
    texts.collect()
}

/// Its schema, and whether it is a group.
async fn field_at(tx: &mut TenantTx, element: &Element) -> Result<(Uuid, bool)> {
    let found = sqlx::query_as(
        "SELECT schema_id, nested_schema_id IS NOT NULL FROM schemas.fields WHERE id = $1",
    )
    .bind(element.id)
    .fetch_optional(tx.conn())
    .await?;
    found.ok_or(Error::NotFound)
}

/// What was lost with it.
enum Lost {
    Whole(Vec<SettingChange>),
    List { values: usize },
    Field { is_group: bool, of_event: bool },
}

async fn delete(tx: &mut TenantTx, known: &'static [Table], element: &Element) -> Result<Lost> {
    Ok(match element.kind {
        Kind::Field => {
            let (schema, is_group) = field_at(tx, element).await?;
            let target = store::target_of(tx, schema).await?;
            let of_event = business::is_event(target.as_deref());
            if of_event {
                modules::enter(tx).await?;
            }
            let tables = own::tables(tx, known).await?;
            store::delete_field(tx, &tables, schema, element.id).await?;
            Lost::Field { is_group, of_event }
        }
        Kind::List => {
            let key = element.key.as_deref().unwrap_or_default();
            let values = lists::delete(tx, key).await?;
            Lost::List { values }
        }
        kind => {
            modules::enter(tx).await?;
            let root = Root {
                table: if kind == Kind::Object {
                    OBJECTS
                } else {
                    LINKED
                },
                id: element.id.to_string(),
            };
            Lost::Whole(wholes_routes::delete(tx, |_| Ok(root)).await?)
        }
    })
}

/// What the screen asks before it deletes something. What refuses it is told now.
pub async fn confirmation(
    tx: &mut TenantTx,
    known: &'static [Table],
    site: &Site,
    key: &str,
) -> Result<Option<Labels>> {
    if let Some(asked) = event_building::confirmation(tx, site, key).await? {
        return Ok(Some(asked));
    }
    if let Some(asked) = whole_building::confirmation(tx, site, key).await? {
        return Ok(Some(asked));
    }
    if let Some(asked) = norm_building::confirmation(tx, site, key).await? {
        return Ok(Some(asked));
    }
    if let Some(asked) = reference_building::confirmation(tx, site, key).await? {
        return Ok(Some(asked));
    }
    let (DELETE, Site::Element(element)) = (key, site) else {
        return list_building::confirmation(tx, site, key).await;
    };
    if !is_of_data(element.kind) {
        return Ok(None);
    }
    let lost = delete(tx, known, element).await?;
    let texts = Language::ALL.iter().map(|language| {
        let text = match &lost {
            Lost::Whole(changes) => going(changes, *language),
            Lost::List { values } => {
                let unused = LIST_UNUSED
                    .get(*language)
                    .replace("{count}", &values.to_string());
                format!("{unused} {}", NO_WAY_BACK.get(*language))
            }
            Lost::Field { is_group, of_event } => {
                let first = if *of_event { EVENTS_KEEP } else { FIELD_UNUSED };
                let mut texts = vec![first.get(*language)];
                texts.extend(is_group.then(|| GROUP_TOO.get(*language)));
                texts.push(NO_WAY_BACK.get(*language));
                texts.join(" ")
            }
        };
        (*language, text)
    });
    Ok(Some(texts.collect()))
}

/// What goes with it, then what is no longer the same elsewhere, by kind.
pub fn going(changes: &[SettingChange], language: Language) -> String {
    let kinds = |changes: &[&SettingChange]| {
        let mut kinds: Vec<(&str, Vec<String>)> = Vec::new();
        for change in changes {
            let told = change.told();
            let Some(title) = told.title else { continue };
            let first = || title.iter().next().map(|(_, name)| name);
            let name = title.get(language).or_else(first).unwrap_or_default();
            let kind = told.names.get(language);
            match kinds.iter_mut().find(|(one, _)| *one == kind) {
                Some((_, names)) => names.push(name.to_owned()),
                None => kinds.push((kind, vec![name.to_owned()])),
            }
        }
        let kinds = kinds.into_iter();
        let kinds = kinds.map(|(kind, names)| format!("{kind} ({})", names.join(", ")));
        kinds.collect::<Vec<_>>().join(", ")
    };
    let is_gone = |change: &&SettingChange| change.action == SettingAction::Removed;
    let (gone, others): (Vec<_>, Vec<_>) = changes.iter().partition(is_gone);
    // It is the first one itself.
    let gone = kinds(gone.get(1..).unwrap_or_default());
    // A field that stays is told with what it is about.
    let others: Vec<_> = others
        .into_iter()
        .filter(|one| one.object != "schema")
        .collect();
    let others = kinds(&others);
    let mut texts = vec![match gone.is_empty() {
        true => ALONE.get(language).to_owned(),
        false => GOES_WITH.get(language).replace("{names}", &gone),
    }];
    if !others.is_empty() {
        texts.push(CHANGES.get(language).replace("{names}", &others));
    }
    texts.push(LATER.get(language).to_owned());
    texts.join(" ")
}

/// The same as on the screen: see `web/src/i18n/fr/removal.ts`.
const GOES_WITH: Names = Names::new(
    "Ce qui part avec : {names}.",
    "What goes with it: {names}.",
    "Lo que se va con él: {names}.",
    "Was mit gelöscht wird: {names}.",
    "Che cosa se ne va insieme: {names}.",
);
const ALONE: Names = Names::new(
    "Rien d'autre ne part avec.",
    "Nothing else goes with it.",
    "Nada más se va con él.",
    "Sonst wird nichts gelöscht.",
    "Nient'altro se ne va insieme.",
);
const CHANGES: Names = Names::new(
    "Ce qui change ailleurs : {names}.",
    "What changes elsewhere: {names}.",
    "Lo que cambia en otros lugares: {names}.",
    "Was sich anderswo ändert: {names}.",
    "Che cosa cambia altrove: {names}.",
);
pub const LATER: Names = Names::new(
    "La production ne change pas encore. Si elle contient des fiches, une personne choisira de les archiver ou de les supprimer pour de bon au moment de la mise en production.",
    "Production does not change yet. If it has records, a person will choose to archive them or delete them for good when this is applied.",
    "La producción todavía no cambia. Si contiene fichas, una persona elegirá archivarlas o eliminarlas definitivamente al aplicarlo.",
    "Die Produktion ändert sich noch nicht. Wenn sie Einträge enthält, wählt eine Person beim Übernehmen, ob sie archiviert oder endgültig gelöscht werden.",
    "La produzione non cambia ancora. Se contiene schede, una persona sceglierà se archiviarle o eliminarle definitivamente al momento di applicare.",
);
const FIELD_UNUSED: Names = Names::new(
    "Aucune fiche ne l'utilise.",
    "No record uses it.",
    "Ninguna ficha lo usa.",
    "Kein Eintrag verwendet es.",
    "Nessuna scheda lo usa.",
);
const EVENTS_KEEP: Names = Names::new(
    "Les évènements déjà partis gardent leur valeur dans le journal.",
    "The events already sent keep their value in the journal.",
    "Los eventos ya enviados conservan su valor en el diario.",
    "Bereits ausgelöste Ereignisse behalten ihren Wert im Protokoll.",
    "Gli eventi già partiti conservano il loro valore nel registro.",
);
const GROUP_TOO: Names = Names::new(
    "Les champs de ce groupe seront supprimés aussi.",
    "The fields of this group will be deleted too.",
    "También se eliminarán los campos de este grupo.",
    "Die Felder dieser Gruppe werden ebenfalls gelöscht.",
    "Verranno eliminati anche i campi di questo gruppo.",
);
const LIST_UNUSED: Names = Names::new(
    "Aucun champ n'utilise cette liste. Valeurs supprimées avec elle : {count}.",
    "No field uses this list. Values deleted with it: {count}.",
    "Ningún campo usa esta lista. Valores eliminados con ella: {count}.",
    "Kein Feld verwendet diese Liste. Mit ihr gelöschte Werte: {count}.",
    "Nessun campo usa questo elenco. Valori eliminati insieme: {count}.",
);
const NO_WAY_BACK: Names = Names::new(
    "On ne pourra pas revenir en arrière.",
    "This cannot be undone.",
    "Esta acción no se puede deshacer.",
    "Das lässt sich nicht rückgängig machen.",
    "L'operazione non si può annullare.",
);
