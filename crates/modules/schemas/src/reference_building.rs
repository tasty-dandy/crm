//! The records that come with an object of the tenant, as a program reads and changes them:
//! several are added at once, and changing one only takes what is different. Nothing that is
//! left out is taken away.

use std::collections::BTreeMap;

use crm_kernel::building::{Built, Form, Parts, Site, Wrong};
use crm_kernel::culture::{Labels, Names};
use crm_kernel::elements::{self, Detail, Element, Kind as Of, Section};
use crm_kernel::fields::{Field, Kind};
use crm_kernel::records::EXTENDED;
use crm_kernel::views::{Column, Kind as Told, Line};
use crm_kernel::{Error, Result, TenantTx};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::building::point;
use crate::elements::{line, section};
use crate::linked::{self, Linked};
use crate::own::{self, OBJECTS, Object};
use crate::reference::{Content, REFERENCE, Reference};
use crate::reference_routes::{self as routes, Input, RowInput};
use crate::{Definition, Reason, forms, modules, store, views};

const ADD: &str = "add_reference";
const UPDATE: &str = "update";
const WITHDRAW: &str = "withdraw";

const RECORDS: &str = "records";
const NAME: &str = "name";
const LINKED: &str = "linked";
const ID: &str = "id";
const REMOVED: &str = "removed";
/// More than anyone reads over before saying yes.
const MAX_RECORDS: usize = 200;

type Given = Map<String, Value>;

const NAME_NAMES: Names = Names::new("Nom", "Name", "Nombre", "Name", "Nome");
const RECORD_NAMES: Names = Names::new("Fiche", "Record", "Ficha", "Eintrag", "Scheda");
const RECORDS_HELP: Names = Names::new(
    "Une ou plusieurs. Si une seule est refusée, aucune n'est ajoutée.",
    "One or several. If a single one is refused, none is added.",
    "Uno o varios. Si se rechaza uno solo, no se añade ninguno.",
    "Einer oder mehrere. Wird ein einziger abgelehnt, wird keiner hinzugefügt.",
    "Uno o più. Se uno solo è rifiutato, non se ne aggiunge nessuno.",
);
const LINK_HELP: Names = Names::new(
    "Seulement une donnée de référence : la fiche (`record`) que dit la section `reference` de son objet.",
    "Only reference data: the record (`record`) that the section `reference` of its object tells.",
    "Solo un dato de referencia: la ficha (`record`) que indica la sección `reference` de su objeto.",
    "Nur ein Referenzdatensatz: der Eintrag (`record`), den der Abschnitt `reference` seines Objekts nennt.",
    "Solo un dato di riferimento: la scheda (`record`) indicata nella sezione `reference` del suo oggetto.",
);
const LINES_HELP: Names = Names::new(
    "Une ligne avec un `id` connu est modifiée, sans `id` elle est ajoutée. Une ligne absente est gardée.",
    "A line with a known `id` is changed, without `id` it is added. One that is left out is kept.",
    "Una línea con un `id` conocido se modifica, sin `id` se añade. Una línea ausente se conserva.",
    "Eine Zeile mit bekannter `id` wird geändert, ohne `id` wird sie hinzugefügt. Eine fehlende Zeile bleibt.",
    "Una riga con un `id` noto viene modificata, senza `id` viene aggiunta. Una riga assente resta.",
);
const ID_NAMES: Names = Names::new("Ligne", "Line", "Línea", "Zeile", "Riga");
const REMOVED_NAMES: Names = Names::new("Retirer", "Remove", "Quitar", "Entfernen", "Rimuovi");
const KEPT_IN_PRODUCTION: Names = Names::new(
    "Si cette fiche a été changée en production, la nouvelle version la gardera comme elle y est.",
    "If this record was changed in production, the new version will keep it as it is there.",
    "Si esta ficha se modificó en producción, la nueva versión la conservará como está allí.",
    "Wurde dieser Eintrag in der Produktion geändert, behält ihn die neue Version so, wie er dort ist.",
    "Se questa scheda è stata modificata in produzione, la nuova versione la manterrà com'è lì.",
);
const NOT_DELIVERED: Names = Names::new(
    "Elle ne sera plus livrée. La fiche déjà en production y reste.",
    "It will no longer come with the module. The record that is already in production stays there.",
    "Ya no se entregará. La ficha que ya está en producción se queda allí.",
    "Er wird nicht mehr mitgeliefert. Der Eintrag, der schon in der Produktion ist, bleibt dort.",
    "Non sarà più fornito. La scheda già in produzione vi resta.",
);
/// Names of what every element has on its page: a property never hides them.
const OWN: [&str; 10] = [
    "name", "key", "type", "group", "shared", "supplied", "module", "names", "object", "record",
];

async fn object_of(tx: &mut TenantTx, element: &Element) -> Result<Option<Object>> {
    let mut all = own::find_all(tx).await?.into_iter();
    Ok(match element.kind {
        Of::Object if element.table == Some(OBJECTS) => all.find(|one| one.id == element.id),
        _ => None,
    })
}

async fn find(tx: &mut TenantTx, id: Uuid) -> Result<Option<Reference>> {
    Ok(
        sqlx::query_as("SELECT * FROM schemas.reference WHERE id = $1")
            .bind(id)
            .fetch_optional(tx.conn())
            .await?,
    )
}

/// The record that comes with this object, and this object.
async fn found(tx: &mut TenantTx, element: &Element) -> Result<(Reference, Object)> {
    let one = find(tx, element.id).await?.ok_or(Error::NotFound)?;
    let mut all = own::find_every(tx).await?.into_iter();
    let object = all.find(|object| object.id == one.object_id);
    Ok((one, object.ok_or(Error::NotFound)?))
}

pub async fn element(tx: &mut TenantTx, id: Uuid) -> Result<Option<Element>> {
    let Some(one) = find(tx, id).await? else {
        return Ok(None);
    };
    let (module, archived_at) = sqlx::query_as(
        "SELECT module, schemas.archived_at('m_' || module || '.' || key)
         FROM schemas.objects WHERE id = $1",
    )
    .bind(one.object_id)
    .fetch_one(tx.conn())
    .await?;
    Ok(Some(Element {
        id,
        table: Some(REFERENCE),
        kind: Of::Reference,
        key: None,
        labels: Labels::in_every_language(&one.name),
        module: Some(module),
        supplied: false,
        archived_at,
    }))
}

/// The tables whose lines come with its records.
async fn tables_of(tx: &mut TenantTx, object: &Object) -> Result<Vec<Linked>> {
    let all = linked::only_lines(linked::find_all(tx).await?);
    let table = object.table();
    let all = all.into_iter();
    Ok(all
        .filter(|one| Some(&one.object) == table.as_ref())
        .collect())
}

async fn definition_of(tx: &mut TenantTx, table: Option<String>) -> Result<Option<Definition>> {
    Ok(match table {
        Some(table) => store::for_target(tx, &table).await?,
        None => None,
    })
}

/// The properties that one can have: it only leads to what comes with a module, and its links
/// never have to.
async fn properties(tx: &mut TenantTx, table: Option<String>) -> Result<Vec<Field>> {
    let objects = own::find_all(tx).await?;
    let tables: Vec<_> = objects.iter().filter_map(Object::table).collect();
    let definition = definition_of(tx, table).await?;
    let definition = definition.map(Definition::without_required_links);
    let leads_out = |key: &str| {
        let mut all = definition.iter().flat_map(Definition::active_fields);
        let field = all.find(|field| Some(field.key.as_str()) == forms::property_key(key));
        let target = field.and_then(|field| field.target.as_ref());
        target.is_some_and(|target| !tables.contains(target))
    };
    let records = tx.records().await?;
    let all = forms::properties(&records, definition.as_ref());
    let all = all.filter(|field| !leads_out(&field.key));
    Ok(all
        .map(|field| match field.kind {
            Kind::Record => field.help(LINK_HELP),
            _ => field,
        })
        .collect())
}

/// `known`: it is there already, and can have lines.
async fn fields_of(tx: &mut TenantTx, object: &Object, known: bool) -> Result<Vec<Field>> {
    let mut all = vec![Field::new(NAME, NAME_NAMES, Kind::Text).required()];
    all.extend(properties(tx, object.table()).await?);
    for table in tables_of(tx, object).await? {
        let mut fields = Vec::new();
        if known {
            fields.push(Field::new(ID, ID_NAMES, Kind::Text));
            fields.push(Field::new(REMOVED, REMOVED_NAMES, Kind::Boolean));
        }
        // What a line that is there already has to have is only known once it is changed.
        let inside = properties(tx, table.table()).await?.into_iter();
        fields.extend(inside.map(|field| Field {
            required: field.required && !known,
            ..field
        }));
        let lines = Field {
            multiple: true,
            fields,
            ..Field::new(format!("{LINKED}.{}", table.key), table.labels, Kind::Group)
        };
        all.push(if known { lines.help(LINES_HELP) } else { lines });
    }
    Ok(all)
}

/// As the parameters have them.
fn under_extended(values: &Given) -> impl Iterator<Item = (String, Value)> {
    let all = values.iter();
    all.map(|(key, value)| (format!("{EXTENDED}.{key}"), value.clone()))
}

fn start_of(one: &Reference) -> Given {
    let mut start = Given::from_iter([(NAME.to_owned(), json!(one.name))]);
    start.extend(under_extended(&one.extended));
    for (key, rows) in &one.linked {
        let rows = rows.iter().map(|row| {
            let mut told = Given::from_iter([(ID.to_owned(), json!(row.id))]);
            told.extend(under_extended(&row.extended));
            Value::Object(told)
        });
        start.insert(format!("{LINKED}.{key}"), rows.collect());
    }
    start
}

pub async fn form(tx: &mut TenantTx, site: &Site, key: &str) -> Result<Option<Form>> {
    let Site::Element(element) = site else {
        return Ok(None);
    };
    if key == ADD {
        let Some(object) = object_of(tx, element).await? else {
            return Ok(None);
        };
        let records = Field {
            multiple: true,
            fields: fields_of(tx, &object, false).await?,
            ..Field::new(RECORDS, Of::Reference.plural(), Kind::Group)
        };
        return Ok(Some(Form {
            fields: vec![records.required().help(RECORDS_HELP)],
            ..Form::default()
        }));
    }
    if element.kind != Of::Reference {
        return Ok(None);
    }
    if key != UPDATE {
        return Ok(Some(Form::default()));
    }
    let (one, object) = found(tx, element).await?;
    let fields = fields_of(tx, &object, true).await?;
    let mut start = start_of(&one);
    // A field that is archived keeps its value, and nobody asks for it.
    start.retain(|key, _| fields.iter().any(|field| field.key == *key));
    let dates = elements::dates(tx, &[(REFERENCE, one.id)]).await?;
    Ok(Some(Form {
        fields,
        start,
        version: Some(dates.version.to_string()),
        ..Form::default()
    }))
}

fn extended_of(given: &Given) -> Given {
    let all = given.iter().filter(|(_, value)| !value.is_null());
    all.filter_map(|(key, value)| Some((forms::property_key(key)?.to_owned(), value.clone())))
        .collect()
}

/// What the screen would send. `now`: the one that is changed.
fn input_of(given: &Given, now: Option<&Reference>) -> Result<Input> {
    let nothing = BTreeMap::new();
    let before = now.map_or(&nothing, |one| &one.linked);
    let mut linked: BTreeMap<String, Vec<RowInput>> = before
        .iter()
        .map(|(key, rows)| {
            let rows = rows.iter().map(|row| RowInput {
                id: Some(row.id),
                extended: row.extended.clone(),
                at: None,
            });
            (key.clone(), rows.collect())
        })
        .collect();
    let lines = given.iter().filter_map(|(key, lines)| {
        let key = key.strip_prefix(LINKED)?.strip_prefix('.')?;
        Some((key, lines.as_array()?))
    });
    for (key, lines) in lines {
        let rows = linked.entry(key.to_owned()).or_default();
        let lines = lines.iter().filter_map(Value::as_object);
        for (at, line) in lines.enumerate() {
            let extended = extended_of(line);
            let Some(id) = line.get(ID).and_then(Value::as_str) else {
                rows.push(RowInput {
                    id: None,
                    extended,
                    at: Some(at),
                });
                continue;
            };
            let found = rows
                .iter()
                .position(|row| row.id.is_some_and(|known| known.to_string() == id));
            let Some(found) = found else {
                let error = Error::invalid(Reason::UnknownValue);
                return Err(error.on(format!("{LINKED}.{key}[{at}].{ID}")));
            };
            if line.get(REMOVED) == Some(&json!(true)) {
                rows.remove(found);
                continue;
            }
            let row = &mut rows[found];
            row.at = Some(at);
            let said = line.keys().filter_map(|key| forms::property_key(key));
            said.for_each(|key| {
                row.extended.remove(key);
            });
            row.extended.extend(extended);
        }
    }
    let name = given.get(NAME).and_then(Value::as_str);
    Ok(Input {
        name: name.unwrap_or_default().to_owned(),
        extended: extended_of(given),
        linked,
    })
}

pub async fn build(
    tx: &mut TenantTx,
    site: &Site,
    key: &str,
    values: &Given,
) -> Result<Option<Built>> {
    let Site::Element(element) = site else {
        return Ok(None);
    };
    if key == ADD {
        let Some(object) = object_of(tx, element).await? else {
            return Ok(None);
        };
        modules::enter(tx).await?;
        return add(tx, &object, values).await.map(Some);
    }
    if element.kind != Of::Reference {
        return Ok(None);
    }
    modules::enter(tx).await?;
    let (one, object) = found(tx, element).await?;
    let note = match key {
        UPDATE => {
            let input = input_of(values, Some(&one))?;
            routes::change(tx, &object, one, input).await?;
            KEPT_IN_PRODUCTION
        }
        WITHDRAW => {
            routes::withdraw(tx, &one).await?;
            NOT_DELIVERED
        }
        _ => return Ok(None),
    };
    Ok(Some(Built::Done {
        id: element.id,
        parts: None,
        note: Some(note.into()),
    }))
}

/// All of them, or what is refused in each.
async fn add(tx: &mut TenantTx, object: &Object, values: &Given) -> Result<Built> {
    let lines = values.get(RECORDS).and_then(Value::as_array);
    let lines = lines.map(Vec::as_slice).unwrap_or_default();
    if lines.len() > MAX_RECORDS {
        let error = Error::invalid(Reason::TooManyItems { max: MAX_RECORDS });
        return Err(error.on(RECORDS));
    }
    let before = Content::read(tx).await?;
    let (mut parts, mut wrong) = (Parts::default(), Vec::new());
    for (at, line) in lines.iter().filter_map(Value::as_object).enumerate() {
        point(tx, "SAVEPOINT line").await?;
        let done = match input_of(line, None) {
            Ok(input) => routes::make(tx, object, &before, input).await,
            Err(error) => Err(error),
        };
        match done {
            Ok(one) => parts.added.push(one.id.to_string()),
            Err(error) if error.reason().is_some() => {
                point(tx, "ROLLBACK TO SAVEPOINT line").await?;
                let field = error.field().map(|field| format!(".{field}"));
                let field = format!("{RECORDS}[{at}]{}", field.unwrap_or_default());
                wrong.push(Wrong { field, error });
            }
            Err(error) => return Err(error),
        }
    }
    if !wrong.is_empty() {
        return Ok(Built::Wrong(wrong));
    }
    routes::follow(tx, &before).await?;
    let others = before.references.iter();
    let others = others.filter(|one| one.object_id == object.id);
    parts.kept = others.map(|one| one.id.to_string()).collect();
    Ok(Built::Done {
        id: object.id,
        parts: Some(parts),
        note: None,
    })
}

/// What the screen tells before one is withdrawn. What refuses it is told now.
pub async fn confirmation(tx: &mut TenantTx, site: &Site, key: &str) -> Result<Option<Labels>> {
    match (key, site) {
        (WITHDRAW, Site::Element(element)) if element.kind == Of::Reference => {
            let (one, _) = found(tx, element).await?;
            routes::withdraw(tx, &one).await?;
            Ok(Some(NOT_DELIVERED.into()))
        }
        _ => Ok(None),
    }
}

/// What is told of one, besides its name.
async fn columns_of(tx: &mut TenantTx, object: &Object) -> Result<Vec<Column>> {
    let definition = definition_of(tx, object.table()).await?;
    let table = object.table().unwrap_or_default();
    let records = tx.records().await?;
    let mut all = records.iter().map(|record| record.object);
    // An object that is archived has no records to open.
    let kind = match all.find(|one| one.table == table) {
        Some(one) => Told::Record(one.name.to_owned()),
        None => Told::Raw,
    };
    let mut columns = vec![Column::new("record", RECORD_NAMES, kind)];
    columns.extend(views::columns(tx, definition.as_ref(), &OWN).await?);
    Ok(columns)
}

fn values_of(one: &Reference) -> Given {
    let mut values = views::named_values(&OWN, one.extended.clone());
    values.insert("record".to_owned(), json!(one.record_id));
    values
}

/// Those of an object, and the rows that they are.
pub async fn section_of(
    tx: &mut TenantTx,
    object: &Object,
) -> Result<(Section, Vec<(&'static str, Uuid)>)> {
    let all = routes::of(tx, object.id).await?;
    let mut columns = vec![Column::new(NAME, NAME_NAMES, Told::Text)];
    columns.extend(columns_of(tx, object).await?);
    let rows = all.iter().map(|one| (REFERENCE, one.id)).collect();
    let lines = all.iter().map(|one| {
        let mut values = values_of(one);
        values.insert(NAME.to_owned(), json!(one.name));
        Line {
            id: Some(one.id),
            values,
        }
    });
    let lines = lines.collect();
    let section = section("reference", Of::Reference.plural(), columns, lines);
    Ok((section.opening(), rows))
}

/// What one of them has, with its lines in the linked tables.
pub async fn detail(tx: &mut TenantTx, element: &Element) -> Result<Detail> {
    let (one, object) = found(tx, element).await?;
    let mut columns = vec![Column::new("object", Of::Object.names(), Told::Text)];
    columns.extend(columns_of(tx, &object).await?);
    let mut values = values_of(&one);
    values.insert("object".to_owned(), json!(object.table()));
    let mut sections = Vec::new();
    for table in tables_of(tx, &object).await? {
        let definition = definition_of(tx, table.table()).await?;
        let mut columns = vec![Column::new(ID, ID_NAMES, Told::Text)];
        columns.extend(views::columns(tx, definition.as_ref(), &[ID]).await?);
        let rows = one.linked.get(&table.key).into_iter().flatten();
        let lines = rows.map(|row| {
            let mut values = views::named_values(&[ID], row.extended.clone());
            values.insert(ID.to_owned(), json!(row.id));
            line(None, Value::Object(values))
        });
        let lines = lines.collect();
        sections.push((table, columns, lines));
    }
    Ok(Detail {
        columns,
        values,
        sections: sections
            .into_iter()
            .map(|(table, columns, lines)| section(table.key, table.labels, columns, lines))
            .collect(),
        rows: Vec::new(),
    })
}
