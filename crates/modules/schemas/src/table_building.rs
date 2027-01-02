//! Making an object or a linked table with its fields, and changing them, as a program does:
//! the grids of the screen ([`asked`]), and the fields in lines ([`field_lines`]).

use crm_kernel::building::{Built, Form, Site};
use crm_kernel::culture::{self, Labels, Language, Names};
use crm_kernel::elements::{self, Element, Kind as Of};
use crm_kernel::parameters::{Parameter, ParameterChoice, ParameterKind};
use crm_kernel::{Error, Reason as Common, Result, TenantTx};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::agreeing::{check_confirmed, confirmed};
use crate::asked::{self, GENERAL};
use crate::building::{LABELS, labels_told, texts};
use crate::field_building::{self, KEY, Place, text};
use crate::field_lines::{self, FIELDS};
use crate::linked::{self, Kind, LINKED, Linked};
use crate::linked_routes::OWN_RIGHTS;
use crate::list_building::{built, kept_in};
use crate::own::{self, OBJECTS, Object};
use crate::own_routes::{self, ObjectInput, ObjectUpdate};
use crate::reach::block_of;
use crate::retention::{self, Chosen};
use crate::{Table, keys, linked_routes, modules, structure};

const ADD_TABLE: &str = "add_table";
const ADD_LINKED_TABLE: &str = "add_linked_table";
const ADD_SPECIALIZATION: &str = "add_specialization";
const UPDATE: &str = "update";

const PLURALS: &str = "plurals";
const OBJECT: &str = "object";
const MODULE: &str = "module";
const GUARD: &str = "guard";

type Given = Map<String, Value>;

const OBJECT_NAMES: Names = Names::new("Objet", "Object", "Objeto", "Objekt", "Oggetto");
const OBJECT_HELP: Names = Names::new(
    "Celui dont chaque fiche aura ses lignes dans cette table.",
    "The one whose records will each have their lines in this table.",
    "Aquel cuyas fichas tendrán cada una sus líneas en esta tabla.",
    "Das Objekt, dessen Einträge jeweils ihre Zeilen in dieser Tabelle haben.",
    "Quello le cui schede avranno ciascuna le proprie righe in questa tabella.",
);

/// What a linked table is made in.
struct Linking {
    /// Name of the object in the schemas, once it is known.
    object: Option<String>,
    /// Name in the schemas of the table linked to it, for a specialization of its rows.
    host: Option<String>,
    /// The objects to choose from, when it is not done on one of them.
    objects: Option<Vec<ParameterChoice>>,
    /// The modules to choose from, when the object does not tell which one.
    homes: Option<Vec<(String, Labels)>>,
    /// The module that will have it, once it is known.
    module: Option<String>,
    kind: Kind,
}

/// None if it is another action.
async fn linking(
    tx: &mut TenantTx,
    known: &'static [Table],
    site: &Site,
    key: &str,
    given: &Given,
) -> Result<Option<Linking>> {
    let mut host = None;
    let (kind, here, object, objects) = match (key, site) {
        (ADD_LINKED_TABLE, Site::Module { key, .. }) => {
            let objects = objects_for(tx, known, key).await?;
            let said = text(given, OBJECT).map(str::to_owned);
            (Kind::Lines, Some(key.clone()), said, Some(objects))
        }
        (ADD_LINKED_TABLE | ADD_SPECIALIZATION, Site::Element(element))
            if element.kind == Of::Object =>
        {
            let kind = match key {
                ADD_SPECIALIZATION => Kind::Specialization,
                _ => Kind::Lines,
            };
            let object = field_building::target_of(tx, known, element).await?;
            (kind, None, Some(object), None)
        }
        (ADD_SPECIALIZATION, Site::Element(element)) if element.kind == Of::LinkedTable => {
            let target = field_building::target_of(tx, known, element).await?;
            if linked::is_specialization(tx, &target).await? {
                return Ok(None);
            }
            let tables = own::tables(tx, known).await?;
            let of = tables.iter().find(|table| table.target == target);
            let of = of.ok_or(Error::NotFound)?.object;
            let object = tables.iter().find(|table| table.name == of);
            host = Some(target);
            let object = object.ok_or(Error::NotFound)?.target.to_owned();
            (Kind::Specialization, None, Some(object), None)
        }
        _ => return Ok(None),
    };
    // In a module of the tenant, it is in that one.
    let own = here.filter(|key| !tx.blocks().iter().any(|block| block.key == key));
    let on = host.as_deref().or(object.as_deref());
    let of_object = on.and_then(own::module_of);
    let only = own.or_else(|| of_object.map(str::to_owned));
    let homes = match (&only, &object) {
        (None, Some(object)) => asked::homes(tx, object).await?,
        _ => None,
    };
    let module = only.or_else(|| match homes.as_deref() {
        Some([(only, _)]) => Some(only.clone()),
        _ => text(given, MODULE).map(str::to_owned),
    });
    Ok(Some(Linking {
        object,
        host,
        objects,
        homes,
        module,
        kind,
    }))
}

/// The objects that a table made in this module can be linked to.
async fn objects_for(
    tx: &mut TenantTx,
    known: &'static [Table],
    module: &str,
) -> Result<Vec<ParameterChoice>> {
    let needs = modules::needs_of(tx, module).await?;
    let tables = own::tables(tx, known).await?;
    let objects = tables.iter().filter(|table| {
        let of = block_of(table.target);
        let is_needed = own::module_of(table.target).is_none() && needs.iter().any(|one| one == of);
        table.owner.is_none() && (of == module || is_needed)
    });
    let objects = objects.map(|table| ParameterChoice::new(table.target, table.one));
    Ok(objects.collect())
}

/// One that the tenant made, with the name of its table in the schemas.
enum Made {
    Object(Object, String),
    Linked(Linked, String),
}

async fn made(tx: &mut TenantTx, site: &Site, key: &str) -> Result<Option<Made>> {
    let (UPDATE, Site::Element(Element { id, kind, .. })) = (key, site) else {
        return Ok(None);
    };
    Ok(match kind {
        Of::Object => {
            let mut all = own::find_all(tx).await?.into_iter();
            let one = all.find(|one| one.id == *id);
            one.and_then(|one| Some(Made::Object(one.clone(), one.table()?)))
        }
        Of::LinkedTable => {
            let mut all = linked::find_all(tx).await?.into_iter();
            let one = all.find(|one| one.id == *id);
            one.and_then(|one| Some(Made::Linked(one.clone(), one.table()?)))
        }
        _ => None,
    })
}

pub async fn form(
    tx: &mut TenantTx,
    known: &'static [Table],
    site: &Site,
    key: &str,
    given: &Given,
) -> Result<Option<Form>> {
    let languages = culture::languages(tx).await?;
    let mut start = Given::new();
    let (mut parameters, place, row) = if let (ADD_TABLE, Site::Module { key, .. }) = (key, site) {
        let place = Place::within(key);
        (asked::for_object(tx, &languages, None).await?, place, None)
    } else if let Some(linking) = linking(tx, known, site, key, given).await? {
        let about = linking.host.as_ref().or(linking.object.as_ref());
        let guards = match (linking.kind, about) {
            (Kind::Specialization, Some(object)) => Some(asked::guards(tx, object).await?),
            _ => None,
        };
        let parameters = asked::for_linked(&languages, true, linking.homes, guards);
        let object = linking.objects.map(|objects| {
            Parameter::new(OBJECT, OBJECT_NAMES, GENERAL, ParameterKind::Choice)
                .required()
                .choices(objects)
                .help(OBJECT_HELP)
        });
        if let Some(module) = &linking.module {
            start.insert(MODULE.to_owned(), json!(module));
        }
        let place = Place::within(linking.module.as_deref().unwrap_or_default());
        (object.into_iter().chain(parameters).collect(), place, None)
    } else if let Some(made) = made(tx, site, key).await? {
        let (labels, parameters, target, row) = match &made {
            Made::Object(one, target) => {
                let plurals = one.plurals.iter();
                start.extend(plurals.map(|(language, name)| {
                    (format!("{PLURALS}.{}", language.code()), json!(name))
                }));
                start.insert(KEY.to_owned(), json!(one.key));
                start.extend(retention::told(&Chosen::of(one)));
                let parameters = asked::for_object(tx, &languages, Some(one)).await?;
                (&one.labels, parameters, target, (OBJECTS, one.id))
            }
            Made::Linked(one, target) => {
                let guards = match one.kind {
                    Kind::Lines => None,
                    Kind::Specialization => {
                        Some(asked::guards(tx, one.host.as_ref().unwrap_or(&one.object)).await?)
                    }
                };
                start.insert(KEY.to_owned(), json!(one.key));
                start.insert(GUARD.to_owned(), json!(one.guard));
                start.insert(OWN_RIGHTS.to_owned(), json!(one.own_rights));
                let mut parameters = asked::for_linked(&languages, false, None, guards);
                if given.get(OWN_RIGHTS) == Some(&json!(false)) {
                    let all = linked_routes::following_again(tx, known, one).await?;
                    parameters.extend(confirmed(&all));
                }
                (&one.labels, parameters, target, (LINKED, one.id))
            }
        };
        start.extend(labels_told(labels));
        let place = Place::at(tx, known, target, None).await?;
        (parameters, place, Some(row))
    } else {
        return Ok(None);
    };
    if row.is_none() {
        let key = text(given, "labels.en").map(keys::of_object);
        start.insert(KEY.to_owned(), json!(key));
    }
    let (fields, told) = field_lines::parameter(tx, known, &place, given).await?;
    start.insert(FIELDS.to_owned(), told);
    parameters.push(fields);
    start.retain(|key, _| parameters.iter().any(|one| one.key == *key));
    let version = match row {
        Some(row) => Some(version(tx, row, &place).await?),
        None => None,
    };
    Ok(Some(Form {
        groups: asked::groups(&parameters),
        parameters,
        start,
        version,
        ..Form::default()
    }))
}

/// It changes with the table and with each of its fields, one that is deleted included.
pub async fn version(tx: &mut TenantTx, row: (&str, Uuid), place: &Place) -> Result<String> {
    let fields = place.beside.iter();
    let fields = fields.map(|field| (structure::FIELDS, field.id));
    let rows: Vec<_> = [row].into_iter().chain(fields).collect();
    let dates = elements::dates(tx, &rows).await?;
    Ok(format!("{}-{}", dates.version, rows.len()))
}

pub async fn build(
    tx: &mut TenantTx,
    known: &'static [Table],
    site: &Site,
    key: &str,
    values: &Given,
) -> Result<Option<Built>> {
    let languages = culture::languages(tx).await?;
    let lines = field_lines::given_in(values);
    let new_key = || keys::of_object(text(values, "labels.en").unwrap_or_default());
    if let (ADD_TABLE, Site::Module { key, .. }) = (key, site) {
        modules::enter(tx).await?;
        let input = ObjectInput {
            key: new_key(),
            labels: texts(values, LABELS, &languages),
            plurals: texts(values, PLURALS, &languages),
        };
        let object = own_routes::make(tx, key, input).await?;
        let merged =
            field_lines::merge(tx, known, &in_schemas(object.table())?, &lines, false).await?;
        return Ok(Some(built(object.id, merged)));
    }
    if let Some(linking) = linking(tx, known, site, key, values).await? {
        modules::enter(tx).await?;
        let missing = |name: &str| Error::invalid(Common::Required).on(name.to_owned());
        let input = linked_routes::Input {
            kind: linking.kind,
            guard: text(values, GUARD).map(str::to_owned),
            object: linking.object.ok_or_else(|| missing(OBJECT))?,
            host: linking.host,
            key: new_key(),
            labels: texts(values, LABELS, &languages),
            own_rights: values.get(OWN_RIGHTS) == Some(&json!(true)),
        };
        let module = linking.module.ok_or_else(|| missing(MODULE))?;
        let table = linked_routes::make(tx, known, module, input).await?;
        let merged =
            field_lines::merge(tx, known, &in_schemas(table.table())?, &lines, false).await?;
        return Ok(Some(built(table.id, merged)));
    }
    let Some(made) = made(tx, site, key).await? else {
        return Ok(None);
    };
    let labels = texts(values, LABELS, &Language::ALL);
    let mut wrong = Vec::new();
    let (id, target) = match made {
        Made::Object(one, target) => {
            let plurals = texts(values, PLURALS, &Language::ALL);
            let was = Chosen::of(&one);
            let chosen = retention::given(values, was.clone())?;
            if (&labels, &plurals, &chosen) != (&one.labels, &one.plurals, &was) {
                modules::enter(tx).await?;
                let input = ObjectUpdate {
                    labels,
                    plurals,
                    retention_years: Some(chosen.years),
                    retention_from: Some(chosen.from),
                };
                let done = own_routes::change(tx, &one, input).await;
                kept_in(&mut wrong, done.map(drop))?;
            }
            (one.id, target)
        }
        Made::Linked(one, target) => {
            let guard = text(values, GUARD).map(str::to_owned);
            let own_rights = values.get(OWN_RIGHTS).and_then(Value::as_bool);
            let own_rights = own_rights.unwrap_or(one.own_rights);
            if (&labels, &guard, own_rights) != (&one.labels, &one.guard, one.own_rights) {
                if !own_rights {
                    let all = linked_routes::following_again(tx, known, &one).await?;
                    if let Some(wrong) = check_confirmed(&all, values) {
                        return Ok(Some(wrong));
                    }
                }
                modules::enter(tx).await?;
                let input = linked_routes::Update {
                    labels,
                    guard,
                    own_rights: Some(own_rights),
                    confirmed: true,
                };
                let done = linked_routes::change(tx, known, &one, input).await;
                kept_in(&mut wrong, done.map(drop))?;
            }
            (one.id, target)
        }
    };
    let (parts, more) = field_lines::merge(tx, known, &target, &lines, false).await?;
    wrong.extend(more);
    Ok(Some(built(id, (parts, wrong))))
}

/// The name of a table that was just made.
fn in_schemas(table: Option<String>) -> Result<String> {
    table.ok_or_else(|| Error::Internal("a table without a name".to_owned()))
}
