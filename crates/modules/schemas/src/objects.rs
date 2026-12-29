//! What the events of this module are about.

use crm_kernel::culture::Names;
use crm_kernel::events::names::{ARCHIVED, CREATED, DELETED, RENAMED, RESTORED};
use crm_kernel::events::{Column, ObjectType, Part};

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

pub static OBJECTS: [ObjectType; 1] = [ObjectType {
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
                key: "options",
                names: Names::new("Choix", "Choices", "Opciones", "Auswahl", "Scelte"),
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
        links: &[("nested_schema_id", "schema")],
    }],
    properties: None,
    events: EVENTS,
}];
