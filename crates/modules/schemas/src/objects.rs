//! What the events of this module are about.

use crm_kernel::culture::Names;
use crm_kernel::events::names::{
    ARCHIVED, CREATED, DELETED, PUT_BACK, RENAMED, REORDERED, RESTORED, UPDATED, WITHDRAWN,
};
use crm_kernel::events::{Column, EventType, ListKey, ObjectType, Part};
use crm_kernel::structure;

use crate::layouts::LAYOUTS;
use crate::lists::{LISTS, OWN_FIELDS, VALUES, ValueEvents};
use crate::modules::MODULES;
use crate::norms::NORMS;
use crate::own::OBJECTS as OWN_OBJECTS;
use crate::personal::{self, PERSONAL};
use crate::searchable::{self, SEARCHABLE};
use crate::{alike, business, duplicates, linked, reference, retention};

crm_kernel::declare_events! { EVENTS:
    SCHEMA_CREATED = "schema.created", CREATED;
    SCHEMA_UPDATED = "schema.updated", RENAMED;
    SCHEMA_ARCHIVED = "schema.archived", ARCHIVED;
    SCHEMA_RESTORED = "schema.restored", RESTORED;
    SCHEMA_DELETED = "schema.deleted", DELETED;
    FIELD_ADDED = "schema.field_added", Names::new("Ajout d'une propriété", "Property added", "Propiedad añadida", "Eigenschaft hinzugefügt", "Proprietà aggiunta");
    FIELD_UPDATED = "schema.field_updated", Names::new("Modification d'une propriété", "Property changed", "Propiedad modificada", "Eigenschaft geändert", "Proprietà modificata");
    FIELD_ARCHIVED = "schema.field_archived", Names::new("Archivage d'une propriété", "Property archived", "Propiedad archivada", "Eigenschaft archiviert", "Proprietà archiviata");
    FIELD_RESTORED = "schema.field_restored", Names::new("Restauration d'une propriété", "Property restored", "Propiedad restaurada", "Eigenschaft wiederhergestellt", "Proprietà ripristinata");
    FIELD_DELETED = "schema.field_deleted", Names::new("Suppression d'une propriété", "Property deleted", "Propiedad eliminada", "Eigenschaft gelöscht", "Proprietà eliminata");
    FIELDS_REORDERED = "schema.fields_reordered", Names::new("Changement d'ordre des propriétés", "Properties reordered", "Propiedades reordenadas", "Eigenschaften neu geordnet", "Proprietà riordinate");
}

crm_kernel::declare_events! { LIST_EVENTS:
    LIST_CREATED = "list.created", CREATED;
    LIST_RENAMED = "list.renamed", RENAMED;
    LIST_DELETED = "list.deleted", DELETED;
}

/// Of the values of the lists that the tenant made.
pub static VALUE_EVENTS: ValueEvents = [
    EventType::declared("list_value.added", CREATED, &[]),
    EventType::declared("list_value.updated", UPDATED, &[]),
    EventType::declared("list_value.reordered", REORDERED, &[]),
    EventType::declared("list_value.archived", WITHDRAWN, &[]),
    EventType::declared("list_value.restored", PUT_BACK, &[]),
    EventType::declared("list_value.deleted", DELETED, &[]),
];

pub static OBJECTS: [ObjectType; 15] = [
    MODULE,
    OBJECT,
    LINKED,
    DUPLICATE_RULE,
    REFERENCE,
    BUSINESS_EVENT,
    SCHEMA,
    LIST,
    VALUE,
    NORM,
    PERSONAL_FIELD,
    SEARCHABLE_FIELD,
    LAYOUT,
    crate::masked::OBJECT,
    crate::approvals::OBJECT,
];

crm_kernel::declare_events! { MODULE_EVENTS:
    MODULE_CREATED = "module.created", CREATED;
    MODULE_UPDATED = "module.updated", UPDATED;
    MODULE_DELETED = "module.deleted", DELETED;
    MODULE_RESTORED = "module.restored", RESTORED;
}

/// One that the tenant made.
const MODULE: ObjectType = ObjectType {
    name: structure::MODULE,
    names: Names::new("Module", "Module", "Módulo", "Modul", "Modulo"),
    table: MODULES,
    list: None,
    id: "id",
    title: &["labels"],
    links: &[("needs", structure::MODULE)],
    fields: &[
        Column {
            key: "key",
            names: Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave"),
        },
        Column {
            key: "labels",
            names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
        },
        Column {
            key: "descriptions",
            names: Names::new(
                "Description",
                "Description",
                "Descripción",
                "Beschreibung",
                "Descrizione",
            ),
        },
        Column {
            key: "needs",
            names: Names::new(
                "A besoin de",
                "Needs",
                "Necesita",
                "Benötigt",
                "Ha bisogno di",
            ),
        },
    ],
    archivable: true,
    parts: &[],
    properties: None,
    events: MODULE_EVENTS,
};

crm_kernel::declare_events! { OBJECT_EVENTS:
    OBJECT_CREATED = "object.created", CREATED;
    OBJECT_UPDATED = "object.updated", RENAMED;
    OBJECT_DELETED = "object.deleted", DELETED;
    OBJECT_RESTORED = "object.restored", RESTORED;
}

/// One that the tenant made in a module.
pub const OBJECT: ObjectType = ObjectType {
    name: "object",
    names: Names::new("Objet", "Object", "Objeto", "Objekt", "Oggetto"),
    table: OWN_OBJECTS,
    list: None,
    id: "id",
    title: &["labels"],
    links: &[("module", structure::MODULE)],
    fields: &[
        Column {
            key: "module",
            names: Names::new("Module", "Module", "Módulo", "Modul", "Modulo"),
        },
        Column {
            key: "key",
            names: Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave"),
        },
        Column {
            key: "labels",
            names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
        },
        Column {
            key: "plurals",
            names: Names::new("Au pluriel", "Plural", "En plural", "Plural", "Al plurale"),
        },
        Column {
            key: retention::YEARS_KEY,
            names: retention::KEEP_YEARS,
        },
        Column {
            key: retention::FROM_KEY,
            names: retention::FROM,
        },
    ],
    archivable: true,
    parts: &[],
    properties: None,
    events: OBJECT_EVENTS,
};

crm_kernel::declare_events! { BUSINESS_EVENT_EVENTS:
    BUSINESS_EVENT_CREATED = "business_event.created", CREATED;
    BUSINESS_EVENT_UPDATED = "business_event.updated", RENAMED;
    BUSINESS_EVENT_DELETED = "business_event.deleted", DELETED;
}

/// The setting of one that the tenant made. One that is sent is an `event`.
pub const BUSINESS_EVENT_NAME: &str = "business_event";

const BUSINESS_EVENT: ObjectType = ObjectType {
    name: BUSINESS_EVENT_NAME,
    names: Names::new(
        "Évènement fonctionnel",
        "Business event",
        "Evento funcional",
        "Fachliches Ereignis",
        "Evento funzionale",
    ),
    table: business::EVENTS,
    list: None,
    id: "id",
    title: &["labels"],
    links: &[("module", structure::MODULE)],
    fields: &[
        Column {
            key: "module",
            names: Names::new("Module", "Module", "Módulo", "Modul", "Modulo"),
        },
        Column {
            key: "key",
            names: Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave"),
        },
        Column {
            key: "labels",
            names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
        },
        Column {
            key: "roles",
            names: Names::new(
                "Qui peut le déclencher",
                "Who can send it",
                "Quién puede activarlo",
                "Wer es auslösen kann",
                "Chi può attivarlo",
            ),
        },
    ],
    archivable: false,
    parts: &[],
    properties: None,
    events: BUSINESS_EVENT_EVENTS,
};

crm_kernel::declare_events! { LINKED_EVENTS:
    LINKED_CREATED = "linked_table.created", CREATED;
    LINKED_UPDATED = "linked_table.updated", RENAMED;
    LINKED_DELETED = "linked_table.deleted", DELETED;
    LINKED_RESTORED = "linked_table.restored", RESTORED;
}

/// One that the tenant linked to an object.
const LINKED: ObjectType = ObjectType {
    name: "linked_table",
    names: Names::new(
        "Table liée",
        "Linked table",
        "Tabla vinculada",
        "Verknüpfte Tabelle",
        "Tabella collegata",
    ),
    table: linked::LINKED,
    list: None,
    id: "id",
    title: &["labels"],
    links: &[("module", structure::MODULE)],
    fields: &[
        Column {
            key: "kind",
            names: Names::new("Standard", "Standard", "Estándar", "Standard", "Standard"),
        },
        Column {
            key: "guard",
            names: Names::new("Guard", "Guard", "Guard", "Guard", "Guard"),
        },
        Column {
            key: "host",
            names: Names::new(
                "Table spécialisée",
                "Specialized table",
                "Tabla especializada",
                "Spezialisierte Tabelle",
                "Tabella specializzata",
            ),
        },
        Column {
            key: "module",
            names: Names::new("Module", "Module", "Módulo", "Modul", "Modulo"),
        },
        Column {
            key: "object",
            names: Names::new("Objet", "Object", "Objeto", "Objekt", "Oggetto"),
        },
        Column {
            key: "key",
            names: Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave"),
        },
        Column {
            key: "labels",
            names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
        },
    ],
    archivable: true,
    parts: &[],
    properties: None,
    events: LINKED_EVENTS,
};

crm_kernel::declare_events! { DUPLICATE_RULE_EVENTS:
    RULE_CREATED = "duplicate_rule.created", CREATED;
    RULE_UPDATED = "duplicate_rule.updated", UPDATED;
    RULE_DELETED = "duplicate_rule.deleted", DELETED;
}

/// What makes a record the duplicate of another one.
const DUPLICATE_RULE: ObjectType = ObjectType {
    name: duplicates::RULE,
    names: Names::new(
        "Règle de dédoublonnage",
        "Duplicate rule",
        "Regla de duplicados",
        "Dublettenregel",
        "Regola sui duplicati",
    ),
    table: duplicates::RULES,
    list: None,
    id: "id",
    title: &["labels"],
    links: &[],
    fields: &[
        Column {
            key: "target",
            names: Names::new("Table", "Table", "Tabla", "Tabelle", "Tabella"),
        },
        Column {
            key: "key",
            names: Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave"),
        },
        Column {
            key: "labels",
            names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
        },
        Column {
            key: "fields",
            names: duplicates::FIELDS_TOGETHER,
        },
        Column {
            key: "loose",
            names: duplicates::LOOSE,
        },
        Column {
            key: "alike",
            names: alike::ALIKE,
        },
    ],
    archivable: false,
    parts: &[],
    properties: None,
    events: DUPLICATE_RULE_EVENTS,
};

/// A record that a module of the tenant brings with it.
const REFERENCE: ObjectType = ObjectType {
    name: "reference_record",
    names: Names::new(
        "Donnée de référence",
        "Reference data",
        "Dato de referencia",
        "Referenzdatensatz",
        "Dato di riferimento",
    ),
    table: reference::REFERENCE,
    list: None,
    id: "id",
    title: &["name"],
    links: &[("object_id", OBJECT.name)],
    fields: &[
        Column {
            key: "object_id",
            names: Names::new("Objet", "Object", "Objeto", "Objekt", "Oggetto"),
        },
        Column {
            key: "name",
            names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
        },
        Column {
            key: "extended",
            names: Names::new("Valeurs", "Values", "Valores", "Werte", "Valori"),
        },
        Column {
            key: "linked",
            names: Names::new(
                "Tables liées",
                "Linked tables",
                "Tablas vinculadas",
                "Verknüpfte Tabellen",
                "Tabelle collegate",
            ),
        },
    ],
    archivable: false,
    parts: &[],
    properties: None,
    events: reference::EVENTS,
};

crm_kernel::declare_events! { LAYOUT_EVENTS:
    LAYOUT_CHANGED = "layout.changed", UPDATED;
    LAYOUT_RESET = "layout.reset", Names::new("Remise en ordre", "Put back in order", "Reordenación", "Zurückgesetzt", "Ripristino");
}

const LAYOUT: ObjectType = ObjectType {
    name: "layout",
    names: Names::new(
        "Disposition d'un diagramme",
        "Layout of a diagram",
        "Disposición de un diagrama",
        "Anordnung eines Diagramms",
        "Disposizione di un diagramma",
    ),
    table: LAYOUTS,
    list: None,
    id: "id",
    title: &["object"],
    links: &[],
    fields: &[
        Column {
            key: "object",
            names: Names::new("Objet", "Object", "Objeto", "Objekt", "Oggetto"),
        },
        Column {
            key: "places",
            names: Names::new(
                "Tables déplacées",
                "Tables moved",
                "Tablas movidas",
                "Verschobene Tabellen",
                "Tabelle spostate",
            ),
        },
    ],
    archivable: false,
    parts: &[],
    properties: None,
    events: LAYOUT_EVENTS,
};

crm_kernel::declare_events! { NORM_EVENTS:
    NORM_CREATED = "norm.created", CREATED;
    NORM_UPDATED = "norm.updated", UPDATED;
    NORM_DELETED = "norm.deleted", DELETED;
}

const NORM_NAMES: Names = Names::new("Norme", "Format", "Norma", "Norm", "Norma");

const NORM: ObjectType = ObjectType {
    name: "norm",
    names: NORM_NAMES,
    table: NORMS,
    list: None,
    id: "id",
    title: &["labels"],
    links: &[],
    fields: &[
        Column {
            key: "key",
            names: Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave"),
        },
        Column {
            key: "labels",
            names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
        },
        Column {
            key: "pattern",
            names: Names::new("Regex", "Regex", "Regex", "Regex", "Regex"),
        },
        Column {
            key: "example",
            names: Names::new(
                "Exemple juste",
                "Correct example",
                "Ejemplo correcto",
                "Richtiges Beispiel",
                "Esempio corretto",
            ),
        },
        Column {
            key: "messages",
            names: Names::new("Message", "Message", "Mensaje", "Meldung", "Messaggio"),
        },
    ],
    archivable: false,
    parts: &[],
    properties: None,
    events: NORM_EVENTS,
};

crm_kernel::declare_events! { PERSONAL_EVENTS:
    PERSONAL_MARKED = "personal_field.marked", Names::new("Marqué comme donnée personnelle", "Marked as personal data", "Marcado como dato personal", "Als personenbezogen gekennzeichnet", "Contrassegnato come dato personale");
    PERSONAL_UNMARKED = "personal_field.unmarked", Names::new("N'est plus une donnée personnelle", "No longer personal data", "Ya no es un dato personal", "Nicht mehr personenbezogen", "Non è più un dato personale");
}

/// A field supplied by the CRM that the tenant says to be personal.
const PERSONAL_FIELD: ObjectType = ObjectType {
    name: "personal_field",
    names: personal::NAMES,
    table: PERSONAL,
    list: None,
    id: "id",
    title: &["key"],
    links: &[],
    fields: &[
        Column {
            key: "table_name",
            names: Names::new("Table", "Table", "Tabla", "Tabelle", "Tabella"),
        },
        Column {
            key: "key",
            names: Names::new("Champ", "Field", "Campo", "Feld", "Campo"),
        },
    ],
    archivable: false,
    parts: &[],
    properties: None,
    events: PERSONAL_EVENTS,
};

crm_kernel::declare_events! { SEARCHABLE_EVENTS:
    SEARCHABLE_MARKED = "searchable_field.marked", Names::new("Ajouté à la recherche globale", "Added to the global search", "Añadido a la búsqueda global", "Zur globalen Suche hinzugefügt", "Aggiunto alla ricerca globale");
    SEARCHABLE_UNMARKED = "searchable_field.unmarked", Names::new("Retiré de la recherche globale", "Removed from the global search", "Quitado de la búsqueda global", "Aus der globalen Suche entfernt", "Tolto dalla ricerca globale");
}

/// A field supplied by the CRM that the tenant has the search look in.
const SEARCHABLE_FIELD: ObjectType = ObjectType {
    name: "searchable_field",
    names: searchable::NAMES,
    table: SEARCHABLE,
    events: SEARCHABLE_EVENTS,
    ..PERSONAL_FIELD
};

const LIST: ObjectType = ObjectType {
    name: "list",
    names: Names::new(
        "Liste de valeurs",
        "List of values",
        "Lista de valores",
        "Werteliste",
        "Elenco di valori",
    ),
    table: LISTS,
    list: None,
    id: "id",
    title: &["labels"],
    links: &[("own_module", structure::MODULE)],
    fields: &[
        Column {
            key: "key",
            names: Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave"),
        },
        Column {
            key: "labels",
            names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
        },
        Column {
            key: "tree",
            names: Names::new(
                "Hiérarchie",
                "Hierarchy",
                "Jerarquía",
                "Hierarchie",
                "Gerarchia",
            ),
        },
        Column {
            key: "own_module",
            names: Names::new("Module", "Module", "Módulo", "Modul", "Modulo"),
        },
    ],
    archivable: false,
    parts: &[],
    properties: None,
    events: LIST_EVENTS,
};

const VALUE: ObjectType = ObjectType {
    name: "list_value",
    names: Names::new(
        "Valeur d'une liste",
        "Value of a list",
        "Valor de una lista",
        "Wert einer Liste",
        "Valore di un elenco",
    ),
    table: VALUES,
    list: Some(ListKey::Own),
    id: "id",
    title: &["labels"],
    links: &[("list", "list"), ("parent_id", "list_value")],
    fields: OWN_FIELDS,
    archivable: false,
    parts: &[],
    properties: None,
    events: &VALUE_EVENTS,
};

const SCHEMA: ObjectType = ObjectType {
    name: "schema",
    names: Names::new(
        "Propriétés d'une table",
        "Properties of a table",
        "Propiedades de una tabla",
        "Eigenschaften einer Tabelle",
        "Proprietà di una tabella",
    ),
    table: "schemas.schemas",
    list: None,
    id: "id",
    title: &["name"],
    links: &[],
    fields: &[
        Column {
            key: "name",
            names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
        },
        Column {
            key: "target",
            names: Names::new("Table", "Table", "Tabla", "Tabelle", "Tabella"),
        },
        Column {
            key: "fields",
            names: Names::new(
                "Propriétés",
                "Properties",
                "Propiedades",
                "Eigenschaften",
                "Proprietà",
            ),
        },
    ],
    archivable: true,
    parts: &[Part {
        field: "fields",
        names: Names::new(
            "Propriété",
            "Property",
            "Propiedad",
            "Eigenschaft",
            "Proprietà",
        ),
        table: "schemas.fields",
        owner: "schema_id",
        columns: &[
            Column {
                key: "key",
                names: Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave"),
            },
            Column {
                key: "labels",
                names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
            },
            Column {
                key: "type",
                names: Names::new("Type", "Type", "Tipo", "Art", "Tipo"),
            },
            Column {
                key: "format",
                names: Names::new("Format", "Format", "Formato", "Format", "Formato"),
            },
            Column {
                key: "personal",
                names: personal::NAMES,
            },
            Column {
                key: "searchable",
                names: searchable::NAMES,
            },
            Column {
                key: "masked",
                names: crate::masked::MASKED,
            },
            Column {
                key: "visible_characters",
                names: crate::masked::VISIBLE,
            },
            Column {
                key: "seen_by",
                names: crate::masked::SEEN_BY,
            },
            Column {
                key: "needs_approval",
                names: crate::approvals::NEEDED,
            },
            Column {
                key: "approvers",
                names: crate::approvals::APPROVERS,
            },
            Column {
                key: "among_team",
                names: crate::named::AMONG,
            },
            Column {
                key: "opens_record",
                names: crate::named::OPENS,
            },
            Column {
                key: "tells_history",
                names: crate::sources::TELLS,
            },
            Column {
                key: "only_one",
                names: crate::one::ONLY,
            },
            Column {
                key: "always_one",
                names: crate::one::ALWAYS,
            },
            Column {
                key: "accepts",
                names: crate::held::ACCEPTED,
            },
            Column {
                key: "max_size",
                names: crate::held::LARGEST,
            },
            Column {
                key: "multiple",
                names: Names::new(
                    "Plusieurs valeurs",
                    "Several values",
                    "Varios valores",
                    "Mehrere Werte",
                    "Più valori",
                ),
            },
            Column {
                key: "required",
                names: Names::new(
                    "Obligatoire",
                    "Required",
                    "Obligatorio",
                    "Pflichtfeld",
                    "Obbligatorio",
                ),
            },
            Column {
                key: "list",
                names: Names::new(
                    "Liste de valeurs",
                    "List of values",
                    "Lista de valores",
                    "Werteliste",
                    "Elenco di valori",
                ),
            },
            Column {
                key: "norm",
                names: NORM_NAMES,
            },
            Column {
                key: "minimum",
                names: Names::new("Minimum", "Minimum", "Mínimo", "Minimum", "Minimo"),
            },
            Column {
                key: "maximum",
                names: Names::new("Maximum", "Maximum", "Máximo", "Maximum", "Massimo"),
            },
            Column {
                key: "guard",
                names: Names::new(
                    "Contrainte",
                    "Constraint",
                    "Restricción",
                    "Bedingung",
                    "Vincolo",
                ),
            },
            Column {
                key: "search_guard",
                names: Names::new(
                    "Filtre de recherche",
                    "Search filter",
                    "Filtro de búsqueda",
                    "Suchfilter",
                    "Filtro di ricerca",
                ),
            },
            Column {
                key: "nested_schema_id",
                names: Names::new(
                    "Groupe de champs",
                    "Group of fields",
                    "Grupo de campos",
                    "Feldgruppe",
                    "Gruppo di campi",
                ),
            },
            Column {
                key: "position",
                names: Names::new("Rang", "Position", "Posición", "Position", "Posizione"),
            },
            Column {
                key: "archived_at",
                names: Names::new(
                    "Archivé le",
                    "Archived on",
                    "Archivado el",
                    "Archiviert am",
                    "Archiviato il",
                ),
            },
        ],
        links: &[
            ("list", "list"),
            ("norm", "norm"),
            ("nested_schema_id", "schema"),
        ],
        properties: None,
    }],
    properties: None,
    events: EVENTS,
};
