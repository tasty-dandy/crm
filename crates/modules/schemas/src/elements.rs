//! What « Modules » has of the data: objects, linked tables and lists, with what each of
//! them is made of. The events and the norms are only named.

use std::collections::{BTreeSet, HashMap};

use chrono::{DateTime, Utc};
use crm_kernel::culture::{Labels, Names};
use crm_kernel::elements::{
    self, Detail, Element, IN_A_MODULE, Kind as Of, Row, Section, fixed_id,
};
use crm_kernel::structure::{Choice, FieldKind, LinkKind, TableKind, TableView, View};
use crm_kernel::views::{Column, Kind, Line, Lines, Table as Told};
use crm_kernel::{Error, Result, TenantTx, culture};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::business::EVENTS;
use crate::duplicates::{self, DuplicateRule};
use crate::linked::{self, LINKED, Linked};
use crate::lists::{self, LISTS, VALUES};
use crate::model::{Field, FieldType};
use crate::norms::NORMS;
use crate::own::{self, OBJECTS, Object};
use crate::personal::{self, Personal};
use crate::retention::Chosen;
use crate::structure::{FIELDS, SCHEMAS};
use crate::{
    Table, alike, approvals, business, event_building, field_building, held, masked, named,
    norm_building, numbers, one, reference_building, retention, searchable, sources, store,
};

pub async fn all(tx: &mut TenantTx) -> Result<Vec<Element>> {
    let mut all = of_program(tx).await?;
    let object = Row {
        archived_at: "schemas.archived_at('m_' || module || '.' || key)",
        ..IN_A_MODULE
    };
    all.extend(elements::rows(tx, Of::Object, OBJECTS, object).await?);
    let linked = Row {
        archived_at: "coalesce(archived_at, schemas.archived_at('m_' || module || '.'),
                               schemas.archived_at(object))",
        ..IN_A_MODULE
    };
    all.extend(elements::rows(tx, Of::LinkedTable, LINKED, linked).await?);
    // Those that say no module are with the objects of the program.
    let list = Row {
        module: "coalesce(own_module, 'base')",
        archived_at: "schemas.archived_at('m_' || own_module || '.')",
        ..IN_A_MODULE
    };
    let supplied: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM schemas.lists WHERE module IS NOT NULL")
            .fetch_all(tx.conn())
            .await?;
    let lists = elements::rows(tx, Of::List, LISTS, list).await?;
    all.extend(lists.into_iter().map(|list| Element {
        supplied: supplied.contains(&list.id),
        ..list
    }));
    all.extend(elements::rows(tx, Of::Event, EVENTS, IN_A_MODULE).await?);
    all.extend(event_building::of_program(tx).await?);
    // Those of the program are only there to be chosen.
    let norm = Row {
        module: "NULL::text",
        archived_at: "NULL::timestamptz",
        ..IN_A_MODULE
    };
    let norms = "(SELECT * FROM schemas.norms WHERE module IS NULL) own";
    let norms = elements::rows(tx, Of::Norm, norms, norm).await?;
    all.extend(norms.into_iter().map(|norm| Element {
        table: Some(NORMS),
        ..norm
    }));
    Ok(all)
}

/// Its objects, and the tables of their parts. Its lists have a row.
async fn of_program(tx: &mut TenantTx) -> Result<Vec<Element>> {
    let blocks = tx.blocks();
    let structure = tx.structure().await?;
    let is_own = |table: &&TableView| blocks.iter().any(|block| block.key == table.block);
    let tables = structure.tables.iter().filter(is_own);
    let tables = tables.filter(|table| table.kind != TableKind::List);
    let elements = tables.map(|table| Element {
        id: id_in_program(table),
        table: None,
        kind: kind_of(table),
        key: Some(name_of(table).to_owned()),
        labels: match table.kind {
            TableKind::Object => table.one.into(),
            _ => table.names.into(),
        },
        module: Some(table.block.to_owned()),
        supplied: true,
        archived_at: None,
    });
    Ok(elements.collect())
}

fn kind_of(table: &TableView) -> Of {
    match table.kind {
        TableKind::Object => Of::Object,
        TableKind::List => Of::List,
        TableKind::Part | TableKind::Relation => Of::LinkedTable,
    }
}

fn id_in_program(table: &TableView) -> Uuid {
    fixed_id(kind_of(table).told().key, table.key)
}

/// A field of the program has no row.
fn id_of_field(table: &TableView, field: &str) -> Uuid {
    fixed_id(Of::Field.told().key, &format!("{}.{field}", table.key))
}

/// What the settings call it, such as the target of a link.
fn name_of(table: &TableView) -> &'static str {
    table.target.unwrap_or(table.key)
}

const NAME: Names = Names::new("Nom", "Name", "Nombre", "Name", "Nome");
const KEY: Names = Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave");
const TYPE: Names = Names::new("Type", "Type", "Tipo", "Typ", "Tipo");
const TYPE_OF_FIELD: Names = Names::new(
    "Type du champ",
    "Type of the field",
    "Tipo del campo",
    "Typ des Feldes",
    "Tipo del campo",
);
const TRANSLATIONS: Names = Names::new(
    "Traductions",
    "Translations",
    "Traducciones",
    "Übersetzungen",
    "Traduzioni",
);
const PLURAL: Names = Names::new("Pluriel", "Plural", "Plural", "Plural", "Plurale");

const KIND: Names = Names::new("Genre", "Kind", "Clase", "Art", "Genere");
const GUARD: Names = Names::new("Seulement si", "Only if", "Solo si", "Nur wenn", "Solo se");

/// The same order as [`linked::Kind`].
const LINKED_KINDS: [Choice; 2] = [
    Choice {
        key: "lines",
        names: Names::new(
            "Plusieurs lignes",
            "Several rows",
            "Varias líneas",
            "Mehrere Zeilen",
            "Più righe",
        ),
    },
    Choice {
        key: "specialization",
        names: Names::new(
            "Spécialisation",
            "Specialization",
            "Especialización",
            "Spezialisierung",
            "Specializzazione",
        ),
    },
];

const ORIGINS: [Choice; 2] = [
    Choice {
        key: "crm",
        names: Names::new(
            "Fourni par le CRM",
            "From the CRM",
            "Del CRM",
            "Vom CRM",
            "Fornito dal CRM",
        ),
    },
    Choice {
        key: "added",
        names: Names::new("Ajouté", "Added", "Añadido", "Hinzugefügt", "Aggiunto"),
    },
];

/// Those of the fields that are added, then those that only the program has.
const TYPES: [Choice; 12] = [
    Choice {
        key: "text",
        names: Names::new("Texte", "Text", "Texto", "Text", "Testo"),
    },
    Choice {
        key: "number",
        names: Names::new("Nombre", "Number", "Número", "Zahl", "Numero"),
    },
    Choice {
        key: "boolean",
        names: Names::new(
            "Oui ou non",
            "Yes or no",
            "Sí o no",
            "Ja oder nein",
            "Sì o no",
        ),
    },
    Choice {
        key: "date",
        names: Names::new("Date", "Date", "Fecha", "Datum", "Data"),
    },
    Choice {
        key: "list",
        names: Names::new(
            "Liste de valeurs",
            "List of values",
            "Lista de valores",
            "Werteliste",
            "Elenco di valori",
        ),
    },
    Choice {
        key: "link",
        names: Names::new(
            "Référence",
            "Reference",
            "Referencia",
            "Verweis",
            "Riferimento",
        ),
    },
    Choice {
        key: "file",
        names: field_building::FILE,
    },
    Choice {
        key: "object",
        names: Names::new(
            "Groupe de champs",
            "Group of fields",
            "Grupo de campos",
            "Feldgruppe",
            "Gruppo di campi",
        ),
    },
    Choice {
        key: "choice",
        names: Names::new("Choix", "Choice", "Opción", "Auswahl", "Scelta"),
    },
    Choice {
        key: "url",
        names: Names::new(
            "Adresse web",
            "Web address",
            "Dirección web",
            "Webadresse",
            "Indirizzo web",
        ),
    },
    Choice {
        key: "country",
        names: Names::new("Pays", "Country", "País", "Land", "Paese"),
    },
    Choice {
        key: "person",
        names: Names::new("Personne", "Person", "Persona", "Person", "Persona"),
    },
];

const LINKS: [Choice; 3] = [
    Choice {
        key: "field",
        names: Names::new("Champ", "Field", "Campo", "Feld", "Campo"),
    },
    Choice {
        key: "linked_table",
        names: Of::LinkedTable.names(),
    },
    Choice {
        key: "relation",
        names: Names::new("Relation", "Relation", "Relación", "Beziehung", "Relazione"),
    },
];

/// What an object, a linked table or a list is made of. `known` are the tables of the
/// program.
pub async fn detail(
    tx: &mut TenantTx,
    known: &'static [Table],
    element: &Element,
) -> Result<Option<Detail>> {
    Ok(match element.kind {
        Of::Object | Of::LinkedTable => Some(of_table(tx, known, element).await?),
        Of::List => Some(of_list(tx, element).await?),
        Of::Value => Some(of_value(tx, element).await?),
        Of::Reference => Some(reference_building::detail(tx, element).await?),
        Of::Norm => Some(norm_building::detail(tx, known, element).await?),
        Of::Event => Some(event_building::detail(tx, element).await?),
        Of::Field => inner_field(tx, known, element.id)
            .await?
            .map(|(_, _, values)| Detail {
                columns: field_details(),
                values,
                ..Detail::default()
            }),
        _ => None,
    })
}

/// A value of a list, or a field of a table, of the program or added, archived or not.
pub async fn inner(
    tx: &mut TenantTx,
    known: &'static [Table],
    id: Uuid,
) -> Result<Option<Element>> {
    if let Some(value) = value(tx, id).await? {
        return Ok(Some(value));
    }
    if let Some(reference) = reference_building::element(tx, id).await? {
        return Ok(Some(reference));
    }
    let found = inner_field(tx, known, id).await?;
    Ok(found.map(|(element, ..)| element))
}

async fn value(tx: &mut TenantTx, id: Uuid) -> Result<Option<Element>> {
    #[derive(sqlx::FromRow)]
    struct Found {
        key: String,
        #[sqlx(json)]
        labels: Labels,
        archived_at: Option<DateTime<Utc>>,
        supplied: bool,
        module: String,
    }
    let found: Option<Found> = sqlx::query_as(
        "SELECT v.key, v.labels, l.module IS NOT NULL AS supplied,
                coalesce(l.own_module, 'base') AS module,
                coalesce(v.archived_at, schemas.archived_at('m_' || l.own_module || '.'))
                    AS archived_at
         FROM schemas.list_values v JOIN schemas.lists l ON l.key = v.list WHERE v.id = $1",
    )
    .bind(id)
    .fetch_optional(tx.conn())
    .await?;
    Ok(found.map(|found| Element {
        id,
        table: Some(VALUES),
        kind: Of::Value,
        key: Some(found.key),
        labels: found.labels,
        module: Some(found.module),
        supplied: found.supplied,
        archived_at: found.archived_at,
    }))
}

/// The list that has it, and the value that contains it.
async fn of_value(tx: &mut TenantTx, element: &Element) -> Result<Detail> {
    let (list, parent): (String, Option<String>) = sqlx::query_as(
        "SELECT v.list, p.key FROM schemas.list_values v
         LEFT JOIN schemas.list_values p ON p.id = v.parent_id WHERE v.id = $1",
    )
    .bind(element.id)
    .fetch_one(tx.conn())
    .await?;
    Ok(Detail {
        columns: vec![
            Column::new("list", Of::List.names(), Kind::Text),
            parent_column(),
        ],
        values: line(None, json!({ "list": list, "parent": parent })).values,
        ..Detail::default()
    })
}

fn parent_column() -> Column {
    let names = Names::new(
        "Fait partie de",
        "Part of",
        "Parte de",
        "Teil von",
        "Parte di",
    );
    Column::new("parent", names, Kind::Text)
}

/// Something of the data, with the key of its table in the structure.
pub async fn table_of(
    tx: &mut TenantTx,
    known: &'static [Table],
    element: &Element,
) -> Result<Option<String>> {
    match element.kind {
        Of::List => Ok(element.key.clone()),
        Of::Value => Ok(
            sqlx::query_scalar("SELECT list FROM schemas.list_values WHERE id = $1")
                .bind(element.id)
                .fetch_optional(tx.conn())
                .await?,
        ),
        Of::Field => {
            let found = inner_field(tx, known, element.id).await?;
            Ok(found.map(|(_, table, _)| table))
        }
        _ => {
            let tables = Tables::read(tx, known, false).await?;
            Ok(tables.of(element.id).map(|table| table.key.to_owned()))
        }
    }
}

/// The field, the key of its table, and what is told of it.
async fn inner_field(
    tx: &mut TenantTx,
    known: &'static [Table],
    id: Uuid,
) -> Result<Option<(Element, String, Map<String, Value>)>> {
    let tables = Tables::read(tx, known, true).await?;
    let personal = Personal::read(tx).await?;
    let properties = store::properties(tx).await?;
    let fields = store::all_fields(tx).await?;
    let archived: HashMap<Uuid, _> = fields.iter().map(|one| (one.id, one.archived_at)).collect();
    for table in &tables.structure.tables {
        let supplied = table
            .fields
            .iter()
            .find(|one| id_of_field(table, one.key) == id);
        let line = match supplied {
            Some(field) => Some(native(&tables, &personal, table, field)),
            None => {
                let mut schemas = properties.schemas.iter();
                let schema = schemas
                    .find(|one| table.target.is_some() && one.target.as_deref() == table.target);
                let mut added = Added::default();
                if let Some(schema) = schema {
                    added.read(&fields, &personal, schema.id, "", false);
                }
                let mut lines = added.active.into_iter().chain(added.archived);
                lines.find(|line| line.id == Some(id))
            }
        };
        let (Some(line), Some(within)) = (line, tables.ids.get(table.key)) else {
            continue;
        };
        let Some(within) = all(tx).await?.into_iter().find(|one| one.id == *within) else {
            continue;
        };
        let mut values = line.values;
        values.insert("field_type".to_owned(), values["type"].clone());
        values.insert("table".to_owned(), json!(name_of(table)));
        let element = Element {
            id,
            table: supplied.is_none().then_some(FIELDS),
            kind: Of::Field,
            key: values["key"].as_str().map(str::to_owned),
            labels: Labels::deserialize(&values["name"]).unwrap_or_default(),
            module: within.module,
            supplied: supplied.is_some(),
            archived_at: archived.get(&id).copied().flatten().or(within.archived_at),
        };
        return Ok(Some((element, table.key.to_owned(), values)));
    }
    of_event(tx, &personal, &fields, id).await
}

/// The same for a field of an event.
async fn of_event(
    tx: &mut TenantTx,
    personal: &Personal,
    fields: &[Field],
    id: Uuid,
) -> Result<Option<(Element, String, Map<String, Value>)>> {
    let Some(field) = fields.iter().find(|one| one.id == id) else {
        return Ok(None);
    };
    let target = store::target_of(tx, field.schema_id).await?;
    let Some(target) = target.filter(|target| business::is_event(Some(target))) else {
        return Ok(None);
    };
    let of = business::event_in(&target);
    let mut events = elements::rows(tx, Of::Event, EVENTS, IN_A_MODULE)
        .await?
        .into_iter();
    let Some(event) = events.find(|one| one.key.as_deref() == of) else {
        return Ok(None);
    };
    let mut added = Added::default();
    added.read(fields, personal, field.schema_id, "", false);
    let mut lines = added.active.into_iter().chain(added.archived);
    let Some(mut values) = lines
        .find(|line| line.id == Some(id))
        .map(|line| line.values)
    else {
        return Ok(None);
    };
    values.insert("field_type".to_owned(), values["type"].clone());
    values.insert("table".to_owned(), json!(target));
    let element = Element {
        id,
        table: Some(FIELDS),
        kind: Of::Field,
        key: Some(field.key.clone()),
        labels: field.labels.clone(),
        module: event.module,
        supplied: false,
        archived_at: field.archived_at.or(event.archived_at),
    };
    Ok(Some((element, target, values)))
}

/// The fields of an event, and the rows that they are made of.
pub async fn fields_of_event(
    tx: &mut TenantTx,
    target: &str,
) -> Result<(Section, Vec<(&'static str, Uuid)>)> {
    let schema = store::id_for_target(tx, target).await?;
    let schema = schema.ok_or(Error::NotFound)?;
    let fields = store::all_fields(tx).await?;
    let personal = Personal::read(tx).await?;
    let mut added = Added::default();
    added.read(&fields, &personal, schema, "", false);
    let rows = rows_of(tx, added.schemas).await?;
    let section = section("fields", Of::Field.plural(), field_columns(), added.active);
    Ok((section.opening(), rows))
}

/// What is not told of every element.
fn field_details() -> Vec<Column> {
    let mut columns = vec![Column::new(
        "table",
        Names::new("Table", "Table", "Tabla", "Tabelle", "Tabella"),
        Kind::Text,
    )];
    columns.extend(
        field_columns()
            .into_iter()
            .filter_map(|column| match column.key.as_str() {
                "name" | "key" | "origin" | "names" => None,
                "type" => Some(Column::new(
                    "field_type",
                    TYPE_OF_FIELD,
                    Kind::Choice((&TYPES).into()),
                )),
                _ => Some(column),
            }),
    );
    columns
}

/// All the tables, and the element that each of them is.
struct Tables {
    structure: View,
    ids: HashMap<String, Uuid>,
    objects: Vec<Object>,
    linked: Vec<Linked>,
}

impl Tables {
    /// Those that are archived are only there beside one that is.
    async fn read(tx: &mut TenantTx, known: &'static [Table], archived: bool) -> Result<Self> {
        let objects = own::find_every(tx).await?;
        let linked = linked::find_every(tx).await?;
        let structure = if archived {
            let reference = culture::reference(tx).await?.language();
            let own = objects.iter().filter_map(|object| object.told(reference));
            let own: Vec<_> = own.collect();
            let tables: Vec<_> = known.iter().chain(own.iter().map(|o| &o.table)).collect();
            let parts = linked::tell(&linked, &tables, reference).into_iter();
            let parts: Vec<_> = parts.map(|linked| &linked.part).collect();
            let own: Vec<_> = own.iter().map(|own| &own.object).collect();
            tx.structure_with(&own, &parts)?
        } else {
            tx.structure().await?
        };
        let program = structure.tables.iter();
        let mut ids: HashMap<String, Uuid> = program
            .map(|table| (table.key.to_owned(), id_in_program(table)))
            .collect();
        ids.extend(
            objects
                .iter()
                .filter_map(|one| Some((one.table()?, one.id))),
        );
        ids.extend(
            linked
                .iter()
                .filter_map(|one| Some((Linked::table(one)?, one.id))),
        );
        Ok(Self {
            structure,
            ids,
            objects,
            linked,
        })
    }

    fn of(&self, id: Uuid) -> Option<&TableView> {
        let mut tables = self.structure.tables.iter();
        tables.find(|table| self.ids.get(table.key) == Some(&id))
    }

    /// What the tenant says of a table that it linked to an object.
    fn linked(&self, id: Option<Uuid>) -> Option<&Linked> {
        self.linked.iter().find(|linked| Some(linked.id) == id)
    }

    fn with_key(&self, key: &str) -> Option<&TableView> {
        self.structure.tables.iter().find(|table| table.key == key)
    }

    /// The object that a field of the tenant leads to.
    fn target(&self, target: &str) -> Option<&TableView> {
        let mut tables = self.structure.tables.iter();
        tables.find(|table| table.target == Some(target))
    }

    fn link(&self, name: impl Into<Labels>, to: &TableView, link: Link<'_>) -> Line {
        let name: Labels = name.into();
        line(
            self.ids.get(to.key).copied(),
            json!({
                "name": name, "link": link.kind, "field": link.field,
                "target": name_of(to), "several": link.several,
            }),
        )
    }
}

struct Link<'a> {
    kind: &'a str,
    /// Key of the field that has it.
    field: Option<&'a str>,
    /// Each record can have several of them.
    several: bool,
}

pub(crate) fn line(id: Option<Uuid>, values: Value) -> Line {
    let values = match values {
        Value::Object(values) => values,
        _ => Map::new(),
    };
    Line { id, values }
}

pub(crate) fn section(
    key: impl Into<String>,
    names: impl Into<Labels>,
    columns: Vec<Column>,
    lines: Vec<Line>,
) -> Section {
    let total = i64::try_from(lines.len()).unwrap_or(i64::MAX);
    Section {
        key: key.into(),
        names: names.into(),
        table: Told {
            object: None,
            columns,
            lines: Lines { lines, total },
        },
        opens: false,
        on_request: false,
    }
}

/// What a table leads to: with what the program arranged, then with the fields that the tenant
/// added to it.
fn links_of(tables: &Tables, table: &TableView, all: &[Field], schema: Option<Uuid>) -> Vec<Line> {
    let mut links = Vec::new();
    for link in &tables.structure.links {
        let (from, to) = (tables.with_key(link.from), tables.with_key(link.to));
        let (Some(from), Some(to)) = (from, to) else {
            continue;
        };
        let (here, there) = (from.key == table.key, to.key == table.key);
        let told = |kind, field, several| Link {
            kind,
            field,
            several,
        };
        match link.kind {
            LinkKind::Column if here && to.kind != TableKind::List => {
                let field = table.fields.iter().find(|one| Some(one.key) == link.field);
                let name = field.map_or(to.one, |field| field.names);
                links.push(tables.link(name, to, told("field", link.field, false)));
            }
            LinkKind::Part | LinkKind::Specialization if here => {
                links.push(tables.link(to.one, to, told("field", link.field, false)));
            }
            LinkKind::Part | LinkKind::Specialization if there => {
                let several = link.kind == LinkKind::Part;
                links.push(tables.link(from.names, from, told("linked_table", None, several)));
            }
            LinkKind::Relation if here => {
                links.push(tables.link(to.names, to, told("relation", None, true)));
            }
            LinkKind::Relation if there => {
                links.push(tables.link(from.names, from, told("relation", None, true)));
            }
            LinkKind::Column | LinkKind::Part | LinkKind::Specialization | LinkKind::Relation => {}
        }
    }
    let own = all.iter().filter(|field| Some(field.schema_id) == schema);
    for field in own.filter(|field| field.archived_at.is_none()) {
        let to = field.target.as_deref().and_then(|name| tables.target(name));
        if let Some(to) = to {
            let link = Link {
                kind: "field",
                field: Some(&field.key),
                several: field.multiple,
            };
            links.push(tables.link(field.labels.clone(), to, link));
        }
    }
    links
}

async fn of_table(tx: &mut TenantTx, known: &'static [Table], element: &Element) -> Result<Detail> {
    let tables = Tables::read(tx, known, element.archived_at.is_some()).await?;
    let table = tables.of(element.id).ok_or(Error::NotFound)?;
    let is_object = table.kind == TableKind::Object;
    let object = tables.objects.iter().find(|one| one.id == element.id);
    let plurals = object.map_or_else(|| table.names.into(), |object| object.plurals.clone());

    let schema = match table.target {
        Some(target) => store::for_target(tx, target).await?,
        None => None,
    };
    let schema = schema.map(|definition| definition.schema.id);
    let all = store::all_fields(tx).await?;
    let personal = Personal::read(tx).await?;
    let mut added = Added::default();
    if let Some(schema) = schema {
        added.read(&all, &personal, schema, "", false);
    }
    let mut fields: Vec<Line> = table
        .fields
        .iter()
        .map(|f| native(&tables, &personal, table, f))
        .collect();
    fields.extend(added.active);

    let links = links_of(&tables, table, &all, schema);
    let rules = duplicates::rules_of(tx, name_of(table)).await?;
    let mut rows = rows_of(tx, added.schemas).await?;
    rows.extend(rules.iter().map(|rule| (duplicates::RULES, rule.id)));
    let mut columns = vec![
        Column::new(
            "standard",
            Names::new("Standard", "Standard", "Estándar", "Standard", "Standard"),
            Kind::Choice((&elements::KINDS).into()),
        ),
        Column::new(
            "target",
            Names::new(
                "Nom dans les liaisons",
                "Name in the links",
                "Nombre en los vínculos",
                "Name in den Verknüpfungen",
                "Nome nei collegamenti",
            ),
            Kind::Text,
        ),
    ];
    let mut values = json!({
        "standard": element.kind.told().key,
        "target": name_of(table),
    });
    if is_object {
        columns.push(Column::new("plural", PLURAL, Kind::Labels));
        columns.push(Column::new(
            "plurals",
            Names::new(
                "Traductions du pluriel",
                "Translations of the plural",
                "Traducciones del plural",
                "Übersetzungen des Plurals",
                "Traduzioni del plurale",
            ),
            Kind::Raw,
        ));
        values["plural"] = json!(plurals);
        values["plurals"] = json!(plurals);
        if let Some(object) = object {
            let chosen = Chosen::of(object);
            let target = name_of(table).to_owned();
            for one in retention::parameters(retention::choices(tx, &target).await?) {
                columns.push(Column::new(one.key, one.names, Kind::Text));
            }
            for (key, value) in retention::told(&chosen) {
                values[key] = value;
            }
        }
    }
    if let Some(linked) = tables.linked(Some(element.id)) {
        columns.push(Column::new(
            "kind",
            KIND,
            Kind::Choice((&LINKED_KINDS).into()),
        ));
        columns.push(Column::new("guard", GUARD, Kind::Text));
        values["kind"] = json!(linked.kind);
        values["guard"] = json!(linked.guard);
    }
    let mut comes_with = None;
    if let Some(object) = object {
        let (section, more) = reference_building::section_of(tx, object).await?;
        rows.extend(more);
        comes_with = Some(section);
    }
    let names = Names::new("Champs", "Fields", "Campos", "Felder", "Campi");
    let archived = Names::new(
        "Champs archivés",
        "Archived fields",
        "Campos archivados",
        "Archivierte Felder",
        "Campi archiviati",
    );
    let sections = vec![
        section("fields", names, field_columns(), fields).opening(),
        section(
            "links",
            Names::new(
                "Liaisons",
                "Links",
                "Vínculos",
                "Verknüpfungen",
                "Collegamenti",
            ),
            link_columns(),
            links,
        )
        .opening(),
        rules_section(&rules),
        section("archived_fields", archived, field_columns(), added.archived)
            .opening()
            .on_request(),
    ];
    Ok(Detail {
        columns,
        values: line(None, values).values,
        sections: sections.into_iter().chain(comes_with).collect(),
        rows,
    })
}

/// What makes two records of a table the same one.
fn rules_section(rules: &[DuplicateRule]) -> Section {
    let lines = rules.iter().map(|rule| {
        let values = json!({
            "key": rule.key, "name": rule.labels, "fields": rule.fields, "loose": rule.loose,
            "alike": rule.alike,
        });
        line(None, values)
    });
    let columns = vec![
        Column::new("key", KEY, Kind::Text),
        Column::new("name", NAME, Kind::Labels),
        Column::new("fields", duplicates::FIELDS_TOGETHER, Kind::Raw),
        Column::new("loose", duplicates::LOOSE, Kind::Boolean),
        Column::new("alike", alike::ALIKE, Kind::Raw),
    ];
    let names = Names::new(
        "Règles de dédoublonnage",
        "Duplicate rules",
        "Reglas de duplicados",
        "Dublettenregeln",
        "Regole sui duplicati",
    );
    section("duplicate_rules", names, columns, lines.collect())
}

/// The fields of some schemas, those that are gone included.
async fn rows_of(tx: &mut TenantTx, schemas: BTreeSet<Uuid>) -> Result<Vec<(&'static str, Uuid)>> {
    let schemas: Vec<Uuid> = schemas.into_iter().collect();
    let texts: Vec<String> = schemas.iter().map(Uuid::to_string).collect();
    let fields: Vec<Uuid> = sqlx::query_scalar(
        "SELECT DISTINCT row_id FROM schemas.fields_history WHERE data ->> 'schema_id' = ANY ($1)",
    )
    .bind(texts)
    .fetch_all(tx.conn())
    .await?;
    let schemas = schemas.into_iter().map(|id| (SCHEMAS, id));
    let fields = fields.into_iter().map(|id| (FIELDS, id));
    Ok(schemas.chain(fields).collect())
}

/// What the tenant added to a table.
#[derive(Default)]
struct Added {
    active: Vec<Line>,
    archived: Vec<Line>,
    /// Its schema, and those of its groups at any depth.
    schemas: BTreeSet<Uuid>,
}

impl Added {
    /// A field of a group comes after it, with its key at the start: `hours.monday`.
    fn read(
        &mut self,
        all: &[Field],
        personal: &Personal,
        schema: Uuid,
        path: &str,
        is_archived: bool,
    ) {
        // A group is never inside itself.
        self.schemas.insert(schema);
        for field in all.iter().filter(|field| field.schema_id == schema) {
            let key = format!("{path}{}", field.key);
            let is_archived = is_archived || field.archived_at.is_some();
            let values = json!({
                "name": field.labels, "key": key, "type": field.field_type.name(),
                "origin": "added", "required": field.required, "several": field.multiple,
                "format": field.format, "list": field.list, "target": field.target,
                "norm": field.norm, "minimum": field.minimum, "maximum": field.maximum,
                "guard": field.guard, "search_guard": field.search_guard,
                "personal": personal.has_added(field.id), "names": field.labels,
                "searchable": field.searchable, "masked": field.masked,
                "visible_characters": field.masked.then_some(field.visible_characters),
                "seen_by": Some(&field.seen_by).filter(|roles| !roles.is_empty()),
                "needs_approval": field.needs_approval,
                "approvers": Some(&field.approvers).filter(|roles| !roles.is_empty()),
                "among_team": field.among_team, "opens_record": field.opens_record,
                "tells_history": field.tells_history,
                "numbered": field.is_numbered(),
                "counter": field.numbering.as_ref().map(|one| &one.counter),
                "number_rule": field.numbering.as_ref().map(|one| &one.rule),
                "only_one": field.only_one, "always_one": field.always_one,
                "accepts": field.accepts, "max_size": field.max_size,
            });
            let lines = if is_archived {
                &mut self.archived
            } else {
                &mut self.active
            };
            lines.push(line(Some(field.id), values));
            let inside = field.nested_schema_id;
            if let (FieldType::Object, Some(inside)) = (field.field_type, inside) {
                self.read(all, personal, inside, &format!("{key}."), is_archived);
            }
        }
    }
}

/// A field that the program gives to the table.
fn native(
    tables: &Tables,
    personal: &Personal,
    table: &TableView,
    field: &crm_kernel::structure::FieldView,
) -> Line {
    let mut links = tables.structure.links.iter();
    let link = links.find(|link| link.from == table.key && link.field == Some(field.key));
    let to = link.and_then(|link| tables.with_key(link.to));
    let kind = match field.kind {
        FieldKind::Text => "text",
        FieldKind::Number => "number",
        FieldKind::Boolean => "boolean",
        FieldKind::Date => "date",
        FieldKind::Choice => "choice",
        FieldKind::Url => "url",
        FieldKind::Country => "country",
        FieldKind::Value => "list",
        // The members are not in a table of « Modules ».
        FieldKind::Object if to.is_none() => "person",
        FieldKind::Object => "link",
    };
    let to = to.map(name_of);
    let names: Labels = field.names.into();
    line(
        Some(id_of_field(table, field.key)),
        json!({
            "name": names, "key": field.key, "type": kind, "origin": "crm",
            "required": field.required, "several": false,
            "personal": personal.has(table.key, field.key), "list": to.filter(|_| kind == "list"), "target": to.filter(|_| kind == "link"),
            "names": names,
        }),
    )
}

fn field_columns() -> Vec<Column> {
    let text = |key: &str, names| Column::new(key, names, Kind::Text);
    let yes = |key: &str, names| Column::new(key, names, Kind::Boolean);
    let raw = |key: &str, names| Column::new(key, names, Kind::Raw);
    vec![
        Column::new("name", NAME, Kind::Labels),
        text("key", KEY),
        Column::new("type", TYPE, Kind::Choice((&TYPES).into())),
        Column::new(
            "origin",
            Names::new("Origine", "Origin", "Origen", "Herkunft", "Origine"),
            Kind::Choice((&ORIGINS).into()),
        ),
        yes(
            "required",
            Names::new(
                "Obligatoire",
                "Required",
                "Obligatorio",
                "Pflichtfeld",
                "Obbligatorio",
            ),
        ),
        yes("several", SEVERAL),
        text(
            "format",
            Names::new("Format", "Format", "Formato", "Format", "Formato"),
        ),
        text("list", Of::List.names()),
        text("target", LEADS_TO),
        text("norm", Of::Norm.names()),
        raw(
            "minimum",
            Names::new("Minimum", "Minimum", "Mínimo", "Minimum", "Minimo"),
        ),
        raw(
            "maximum",
            Names::new("Maximum", "Maximum", "Máximo", "Maximum", "Massimo"),
        ),
        text(
            "guard",
            Names::new(
                "Guard à l'enregistrement",
                "Guard when saving",
                "Guard al guardar",
                "Guard beim Speichern",
                "Guard al salvataggio",
            ),
        ),
        text(
            "search_guard",
            Names::new(
                "Guard de la recherche",
                "Guard of the search",
                "Guard de la búsqueda",
                "Guard der Suche",
                "Guard della ricerca",
            ),
        ),
        yes("personal", personal::NAMES),
        yes("searchable", searchable::NAMES),
        yes("masked", masked::MASKED),
        raw("visible_characters", masked::VISIBLE),
        raw("seen_by", masked::SEEN_BY),
        yes("needs_approval", approvals::NEEDED),
        raw("approvers", approvals::APPROVERS),
        raw("among_team", named::AMONG),
        yes("opens_record", named::OPENS),
        yes("tells_history", sources::TELLS),
        yes("numbered", numbers::NUMBERED),
        text("counter", numbers::COUNTER),
        text("number_rule", numbers::RULE),
        yes("only_one", one::ONLY),
        yes("always_one", one::ALWAYS),
        raw("accepts", held::ACCEPTED),
        raw("max_size", held::LARGEST),
        raw("names", TRANSLATIONS),
    ]
}

const SEVERAL: Names = Names::new("Plusieurs", "Several", "Varios", "Mehrere", "Più di uno");

const LEADS_TO: Names = Names::new("Mène à", "Leads to", "Lleva a", "Führt zu", "Porta a");

fn link_columns() -> Vec<Column> {
    vec![
        Column::new("name", NAME, Kind::Labels),
        Column::new(
            "link",
            Names::new(
                "Liaison par",
                "Linked by",
                "Vinculado por",
                "Verknüpft über",
                "Tramite",
            ),
            Kind::Choice((&LINKS).into()),
        ),
        Column::new(
            "field",
            Names::new("Champ", "Field", "Campo", "Feld", "Campo"),
            Kind::Text,
        ),
        Column::new("target", LEADS_TO, Kind::Text),
        Column::new("several", SEVERAL, Kind::Boolean),
    ]
}

async fn of_list(tx: &mut TenantTx, element: &Element) -> Result<Detail> {
    let key = element.key.as_deref().unwrap_or_default();
    let tree: bool = sqlx::query_scalar("SELECT tree FROM schemas.lists WHERE id = $1")
        .bind(element.id)
        .fetch_one(tx.conn())
        .await?;
    #[derive(sqlx::FromRow)]
    struct Found {
        id: Uuid,
        key: String,
        #[sqlx(json)]
        labels: Labels,
        parent: Option<String>,
        archived: bool,
    }
    let found: Vec<Found> = sqlx::query_as(
        "SELECT v.id, v.key, v.labels, p.key AS parent, v.archived_at IS NOT NULL AS archived
             FROM schemas.list_values v LEFT JOIN schemas.list_values p ON p.id = v.parent_id
             WHERE v.list = $1 ORDER BY v.position, v.id",
    )
    .bind(key)
    .fetch_all(tx.conn())
    .await?;
    let (mut active, mut archived) = (Vec::new(), Vec::new());
    for one in found {
        let values = json!({
            "name": one.labels, "key": one.key, "parent": one.parent, "names": one.labels,
        });
        let lines = if one.archived {
            &mut archived
        } else {
            &mut active
        };
        lines.push(line(Some(one.id), values));
    }
    let columns = || {
        vec![
            Column::new("name", NAME, Kind::Labels),
            Column::new("key", KEY, Kind::Text),
            parent_column(),
            Column::new("names", TRANSLATIONS, Kind::Raw),
        ]
    };
    let rows = lists::rows_of(tx, key).await?;
    let names = Names::new("Valeurs", "Values", "Valores", "Werte", "Valori");
    let gone = Names::new(
        "Valeurs archivées",
        "Archived values",
        "Valores archivados",
        "Archivierte Werte",
        "Valori archiviati",
    );
    Ok(Detail {
        columns: vec![Column::new(
            "tree",
            Names::new(
                "Valeurs à plusieurs niveaux",
                "Values on several levels",
                "Valores en varios niveles",
                "Werte auf mehreren Ebenen",
                "Valori su più livelli",
            ),
            Kind::Boolean,
        )],
        values: line(None, json!({ "tree": tree })).values,
        sections: vec![
            section("values", names, columns(), active).opening(),
            section("archived_values", gone, columns(), archived)
                .opening()
                .on_request(),
        ],
        rows: rows.into_iter().map(|id| (VALUES, id)).collect(),
    })
}
