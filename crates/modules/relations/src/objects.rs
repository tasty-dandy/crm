//! What the events of this module are about.

use crm_kernel::culture::Names;
use crm_kernel::events::names::{ARCHIVED, CREATED, DELETED, RESTORED, UPDATED};
use crm_kernel::events::{Column, ObjectType};
use crm_kernel::structure::MODULE;

use crate::{RELATION, RELATIONS, TYPE, TYPES};

crm_kernel::declare_events! { TYPE_EVENTS:
    TYPE_CREATED = "relation_type.created", CREATED;
    TYPE_UPDATED = "relation_type.updated", UPDATED;
    TYPE_ARCHIVED = "relation_type.archived", ARCHIVED;
    TYPE_RESTORED = "relation_type.restored", RESTORED;
    TYPE_DELETED = "relation_type.deleted", DELETED;
}

crm_kernel::declare_events! { RELATION_EVENTS:
    RELATION_CREATED = "relation.created", Names::new(
        "Ajout d'une liaison",
        "Relation added",
        "Relación añadida",
        "Beziehung hinzugefügt",
        "Relazione aggiunta",
    );
    RELATION_UPDATED = "relation.updated", Names::new(
        "Modification d'une liaison",
        "Relation changed",
        "Relación modificada",
        "Beziehung geändert",
        "Relazione modificata",
    );
    RELATION_DELETED = "relation.deleted", Names::new(
        "Retrait d'une liaison",
        "Relation removed",
        "Relación retirada",
        "Beziehung entfernt",
        "Relazione rimossa",
    );
}

const fn column(key: &'static str, names: Names) -> Column {
    Column { key, names }
}

pub static OBJECTS: [ObjectType; 2] = [
    ObjectType {
        name: TYPE,
        names: Names::new(
            "Type de liaison",
            "Type of relation",
            "Tipo de relación",
            "Beziehungstyp",
            "Tipo di relazione",
        ),
        table: TYPES,
        list: None,
        id: "id",
        title: &["labels"],
        links: &[("module", MODULE)],
        fields: &[
            column(
                "module",
                Names::new("Module", "Module", "Módulo", "Modul", "Modulo"),
            ),
            column(
                "key",
                Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave"),
            ),
            column(
                "labels",
                Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
            ),
            column("inverse", crate::asked::INVERSE),
            column("source", crate::asked::SOURCE),
            column("target", crate::asked::TARGET),
            column("sources", crate::asked::SOURCES),
            column("targets", crate::asked::TARGETS),
            column("middle", crate::asked::MIDDLE),
            column("guard", crate::asked::GUARD),
            column("offer_guard", crate::asked::OFFER),
            column("search_guard", crate::asked::SEARCH),
        ],
        archivable: true,
        parts: &[],
        properties: None,
        events: TYPE_EVENTS,
    },
    ObjectType {
        name: RELATION,
        names: Names::new("Liaison", "Relation", "Relación", "Beziehung", "Relazione"),
        table: RELATIONS,
        list: None,
        id: "id",
        title: &["type_id"],
        links: &[("type_id", TYPE)],
        fields: &[
            column(
                "type_id",
                Names::new("Liaison", "Relation", "Relación", "Beziehung", "Relazione"),
            ),
            column("source_object", crate::asked::SOURCE),
            column(
                "source_id",
                Names::new(
                    "Fiche de départ",
                    "Record it starts from",
                    "Ficha de origen",
                    "Ausgangseintrag",
                    "Scheda di partenza",
                ),
            ),
            column("target_object", crate::asked::TARGET),
            column(
                "target_id",
                Names::new(
                    "Fiche d'arrivée",
                    "Record it leads to",
                    "Ficha de destino",
                    "Zieleintrag",
                    "Scheda di arrivo",
                ),
            ),
            column("middle_object", crate::asked::MIDDLE),
            column(
                "middle_id",
                Names::new(
                    "Fiche au milieu",
                    "Record in the middle",
                    "Ficha intermedia",
                    "Eintrag in der Mitte",
                    "Scheda intermedia",
                ),
            ),
        ],
        archivable: false,
        parts: &[],
        properties: None,
        events: RELATION_EVENTS,
    },
];
