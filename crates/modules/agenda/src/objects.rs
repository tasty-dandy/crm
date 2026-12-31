//! What the events of this module are about.

use crm_kernel::culture::Names;
use crm_kernel::events::names::{CREATED, DELETED, UPDATED};
use crm_kernel::events::{Column, ObjectType};
use crm_kernel::structure::MODULE;

use crate::{RULE, RULES};

crm_kernel::declare_events! { RULE_EVENTS:
    RULE_CREATED = "date_rule.created", CREATED;
    RULE_UPDATED = "date_rule.updated", UPDATED;
    RULE_DELETED = "date_rule.deleted", DELETED;
}

const fn column(key: &'static str, names: Names) -> Column {
    Column { key, names }
}

pub static OBJECTS: [ObjectType; 1] = [ObjectType {
    name: RULE,
    names: Names::new(
        "Date qui déclenche un évènement",
        "Date that triggers an event",
        "Fecha que activa un evento",
        "Datum, das ein Ereignis auslöst",
        "Data che attiva un evento",
    ),
    table: RULES,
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
            "event",
            Names::new("Évènement", "Event", "Evento", "Ereignis", "Evento"),
        ),
        column(
            "object",
            Names::new("Porte sur", "About", "Trata de", "Betrifft", "Riguarda"),
        ),
        column(
            "field",
            Names::new(
                "Champ date",
                "Date field",
                "Campo de fecha",
                "Datumsfeld",
                "Campo data",
            ),
        ),
        column(
            "labels",
            Names::new("Date", "Date", "Fecha", "Datum", "Data"),
        ),
        column(
            "amount",
            Names::new("Délai", "Delay", "Plazo", "Frist", "Scarto"),
        ),
        column(
            "unit",
            Names::new(
                "Unité du délai",
                "Unit of the delay",
                "Unidad del plazo",
                "Einheit der Frist",
                "Unità dello scarto",
            ),
        ),
        column(
            "side",
            Names::new(
                "Avant ou après",
                "Before or after",
                "Antes o después",
                "Vorher oder nachher",
                "Prima o dopo",
            ),
        ),
        column("at", Names::new("Heure", "Time", "Hora", "Uhrzeit", "Ora")),
        column(
            "timezone_of",
            Names::new(
                "Fuseau horaire de",
                "Time zone of",
                "Zona horaria de",
                "Zeitzone von",
                "Fuso orario di",
            ),
        ),
        column(
            "timezone_link",
            Names::new(
                "Lien vers ce fuseau",
                "Link to this time zone",
                "Vínculo a esta zona",
                "Verknüpfung zu dieser Zeitzone",
                "Collegamento a questo fuso",
            ),
        ),
        column(
            "guard",
            Names::new("Seulement si", "Only if", "Solo si", "Nur wenn", "Solo se"),
        ),
        column(
            "when_past",
            Names::new(
                "Date déjà passée",
                "Date already past",
                "Fecha ya pasada",
                "Datum bereits vergangen",
                "Data già passata",
            ),
        ),
        column(
            "values",
            Names::new(
                "Champs de l'évènement",
                "Fields of the event",
                "Campos del evento",
                "Felder des Ereignisses",
                "Campi dell'evento",
            ),
        ),
        column(
            "version",
            Names::new("Version", "Version", "Versión", "Version", "Versione"),
        ),
    ],
    archivable: false,
    parts: &[],
    properties: None,
    events: RULE_EVENTS,
}];
