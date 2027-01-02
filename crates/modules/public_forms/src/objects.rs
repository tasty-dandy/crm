//! What the events of this module are about.

use crm_kernel::culture::Names;
use crm_kernel::events::names::{CREATED, DELETED, UPDATED};
use crm_kernel::events::{Column, ObjectType};
use crm_kernel::structure::MODULE;

use crate::{FORM, FORMS, OPENING, OPENINGS};

crm_kernel::declare_events! { FORM_EVENTS:
    FORM_CREATED = "public_form.created", CREATED;
    FORM_UPDATED = "public_form.updated", UPDATED;
    FORM_DELETED = "public_form.deleted", DELETED;
}

crm_kernel::declare_events! { OPENING_EVENTS:
    OPENING_UPDATED = "public_form_opening.updated", UPDATED;
}

const fn column(key: &'static str, names: Names) -> Column {
    Column { key, names }
}

pub static OBJECTS: [ObjectType; 2] = [
    ObjectType {
        name: FORM,
        names: Names::new(
            "Formulaire public",
            "Public form",
            "Formulario público",
            "Öffentliches Formular",
            "Modulo pubblico",
        ),
        table: FORMS,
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
            column(
                "object",
                Names::new("Fiche visée", "Record", "Ficha", "Eintrag", "Scheda"),
            ),
            column(
                "rule",
                Names::new(
                    "Retrouvée par",
                    "Found by",
                    "Encontrada por",
                    "Gefunden über",
                    "Trovata con",
                ),
            ),
            column(
                "event",
                Names::new(
                    "Évènement envoyé",
                    "Event sent",
                    "Evento enviado",
                    "Gesendetes Ereignis",
                    "Evento inviato",
                ),
            ),
            column(
                "questions",
                Names::new("Questions", "Questions", "Preguntas", "Fragen", "Domande"),
            ),
            column(
                "presets",
                Names::new(
                    "Rempli d'office",
                    "Filled in automatically",
                    "Rellenado automáticamente",
                    "Automatisch ausgefüllt",
                    "Compilato automaticamente",
                ),
            ),
            column(
                "languages",
                Names::new("Langues", "Languages", "Idiomas", "Sprachen", "Lingue"),
            ),
            column(
                "thanks",
                Names::new(
                    "Message après l'envoi",
                    "Message after sending",
                    "Mensaje tras el envío",
                    "Nachricht nach dem Senden",
                    "Messaggio dopo l'invio",
                ),
            ),
            column(
                "page",
                Names::new(
                    "Page après l'envoi",
                    "Page after sending",
                    "Página tras el envío",
                    "Seite nach dem Senden",
                    "Pagina dopo l'invio",
                ),
            ),
            column(
                "closed",
                Names::new(
                    "Message une fois fermé",
                    "Message once closed",
                    "Mensaje una vez cerrado",
                    "Nachricht nach dem Schließen",
                    "Messaggio a modulo chiuso",
                ),
            ),
            column(
                "consent",
                Names::new(
                    "Accord demandé",
                    "Consent asked for",
                    "Consentimiento solicitado",
                    "Erbetene Einwilligung",
                    "Consenso richiesto",
                ),
            ),
            column(
                "campaign",
                Names::new(
                    "Garder la campagne (utm)",
                    "Keep the campaign (utm)",
                    "Guardar la campaña (utm)",
                    "Kampagne behalten (utm)",
                    "Conserva la campagna (utm)",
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
        events: FORM_EVENTS,
    },
    ObjectType {
        name: OPENING,
        names: Names::new(
            "Ouverture d'un formulaire public",
            "Opening of a public form",
            "Apertura de un formulario público",
            "Freigabe eines öffentlichen Formulars",
            "Apertura di un modulo pubblico",
        ),
        table: OPENINGS,
        list: None,
        id: "id",
        title: &[],
        links: &[("id", FORM)],
        fields: &[
            column(
                "id",
                Names::new("Formulaire", "Form", "Formulario", "Formular", "Modulo"),
            ),
            column(
                "open",
                Names::new("Ouvert", "Open", "Abierto", "Offen", "Aperto"),
            ),
            column(
                "sites",
                Names::new(
                    "Sites autorisés",
                    "Allowed sites",
                    "Sitios autorizados",
                    "Erlaubte Websites",
                    "Siti autorizzati",
                ),
            ),
        ],
        archivable: false,
        parts: &[],
        properties: None,
        events: OPENING_EVENTS,
    },
];
