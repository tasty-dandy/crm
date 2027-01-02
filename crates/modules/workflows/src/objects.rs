//! What the events of this module are about.

use crm_kernel::culture::Names;
use crm_kernel::events::names::{CREATED, DELETED, UPDATED};
use crm_kernel::events::{Column, ObjectType};
use crm_kernel::structure::MODULE;

use crate::{
    AUTOMATION, AUTOMATIONS, CALLS, FAILURES, INSTANCES, RECORDS, REFUSALS, RUNS, WORKFLOW,
    WORKFLOWS,
};

/// A record that follows a workflow.
pub const INSTANCE: &str = "workflow_instance";
/// What a workflow could not do for a record.
pub const FAILURE: &str = "workflow_failure";
/// A record of a workflow, that it made or that someone added there.
pub const RECORD: &str = "workflow_record";

/// The call of an outside service by a workflow.
pub const CALL: &str = "workflow_call";

/// An automation that was started on a record.
pub const RUN: &str = "automation_run";

/// An event that had nothing start.
pub const REFUSAL: &str = "workflow_refusal";

crm_kernel::declare_events! { WORKFLOW_EVENTS:
    WORKFLOW_CREATED = "workflow.created", CREATED;
    WORKFLOW_UPDATED = "workflow.updated", UPDATED;
    WORKFLOW_DELETED = "workflow.deleted", DELETED;
}

crm_kernel::declare_events! { AUTOMATION_EVENTS:
    AUTOMATION_CREATED = "automation.created", CREATED;
    AUTOMATION_UPDATED = "automation.updated", UPDATED;
    AUTOMATION_DELETED = "automation.deleted", DELETED;
}

crm_kernel::declare_events! { INSTANCE_EVENTS:
    STARTED = "workflow_instance.started", Names::new(
        "Départ d'un workflow",
        "Workflow started",
        "Inicio de un workflow",
        "Workflow gestartet",
        "Avvio di un workflow",
    );
    ADVANCED = "workflow_instance.advanced", Names::new(
        "Changement d'étape",
        "Step changed",
        "Cambio de etapa",
        "Schrittwechsel",
        "Cambio di fase",
    );
    FORCED = "workflow_instance.forced", Names::new(
        "Étape forcée",
        "Step forced",
        "Etapa forzada",
        "Schritt erzwungen",
        "Fase forzata",
    );
    MOVED = "workflow_instance.moved", Names::new(
        "Passage à une autre version d'un workflow",
        "Moved to another version of a workflow",
        "Paso a otra versión de un workflow",
        "Wechsel zu einer anderen Version eines Workflows",
        "Passaggio a un'altra versione di un workflow",
    );
    STOPPED = "workflow_instance.stopped", Names::new(
        "Arrêt d'un workflow",
        "Workflow stopped",
        "Parada de un workflow",
        "Workflow angehalten",
        "Arresto di un workflow",
    );
    START_REFUSED = "workflow_instance.start_refused", Names::new(
        "Workflow déjà en cours",
        "Workflow already in progress",
        "Workflow ya en curso",
        "Workflow läuft bereits",
        "Workflow già in corso",
    );
    ACTED = "workflow_instance.acted", Names::new(
        "Action programmée faite",
        "Scheduled action done",
        "Acción programada realizada",
        "Geplante Aktion ausgeführt",
        "Azione programmata eseguita",
    );
    PASSED_OVER = "workflow_instance.action_passed_over", Names::new(
        "Action programmée passée",
        "Scheduled action skipped",
        "Acción programada omitida",
        "Geplante Aktion übersprungen",
        "Azione programmata saltata",
    );
    OVERDUE = "workflow_instance.overdue", Names::new(
        "Trop longtemps à une étape",
        "Too long at a step",
        "Demasiado tiempo en una etapa",
        "Zu lange in einem Schritt",
        "Troppo tempo in una fase",
    );
    RECORDS_MADE = "workflow_instance.records_made", Names::new(
        "Fiches créées par un workflow",
        "Records created by a workflow",
        "Fichas creadas por un workflow",
        "Von einem Workflow erstellte Einträge",
        "Schede create da un workflow",
    );
    RECORDS_FOUND = "workflow_instance.records_found", Names::new(
        "Fiches retrouvées par un workflow",
        "Records found by a workflow",
        "Fichas encontradas por un workflow",
        "Von einem Workflow gefundene Einträge",
        "Schede ritrovate da un workflow",
    );
    RECORD_ADDED = "workflow_instance.record_added", Names::new(
        "Fiche ajoutée à un workflow",
        "Record added to a workflow",
        "Ficha añadida a un workflow",
        "Eintrag zu einem Workflow hinzugefügt",
        "Scheda aggiunta a un workflow",
    );
}

crm_kernel::declare_events! { FAILURE_EVENTS:
    FAILED = "workflow_failure.created", Names::new(
        "Action d'un workflow refusée",
        "Workflow action refused",
        "Acción de un workflow rechazada",
        "Workflow-Aktion abgelehnt",
        "Azione di un workflow rifiutata",
    );
}

crm_kernel::declare_events! { CALL_EVENTS:
    CALL_DONE = "workflow_call.done", Names::new(
        "Service appelé par un workflow",
        "Service called by a workflow",
        "Servicio llamado por un workflow",
        "Von einem Workflow aufgerufener Dienst",
        "Servizio chiamato da un workflow",
    );
    CALL_FAILED = "workflow_call.failed", Names::new(
        "Appel d'un service échoué",
        "Service call failed",
        "Llamada a un servicio fallida",
        "Aufruf eines Dienstes fehlgeschlagen",
        "Chiamata a un servizio non riuscita",
    );
}

crm_kernel::declare_events! { RUN_EVENTS:
    RUN_STARTED = "automation_run.started", Names::new(
        "Départ d'un automatisme",
        "Automation started",
        "Inicio de un automatismo",
        "Automatisierung gestartet",
        "Avvio di un automatismo",
    );
    RUN_ENDED = "automation_run.ended", Names::new(
        "Fin d'un automatisme",
        "Automation ended",
        "Fin de un automatismo",
        "Automatisierung beendet",
        "Fine di un automatismo",
    );
    RUN_FAILED = "automation_run.failed", Names::new(
        "Automatisme arrêté par une erreur",
        "Automation stopped by an error",
        "Automatismo detenido por un error",
        "Automatisierung durch einen Fehler gestoppt",
        "Automatismo interrotto da un errore",
    );
    RUN_STOPPED = "automation_run.stopped", Names::new(
        "Automatisme arrêté",
        "Automation stopped",
        "Automatismo detenido",
        "Automatisierung gestoppt",
        "Automatismo interrotto",
    );
    RUN_MADE = "automation_run.record_made", Names::new(
        "Fiche créée par un automatisme",
        "Record created by an automation",
        "Ficha creada por un automatismo",
        "Von einer Automatisierung erstellter Eintrag",
        "Scheda creata da un automatismo",
    );
    RUN_FOUND = "automation_run.record_found", Names::new(
        "Fiche retrouvée par un automatisme",
        "Record found by an automation",
        "Ficha encontrada por un automatismo",
        "Von einer Automatisierung gefundener Eintrag",
        "Scheda ritrovata da un automatismo",
    );
}

crm_kernel::declare_events! { REFUSAL_EVENTS:
    RUN_REFUSED = "workflow_refusal.automation", Names::new(
        "Automatisme non démarré",
        "Automation not started",
        "Automatismo no iniciado",
        "Automatisierung nicht gestartet",
        "Automatismo non avviato",
    );
    REFUSED = "workflow_refusal.created", Names::new(
        "Workflow non démarré",
        "Workflow not started",
        "Workflow no iniciado",
        "Workflow nicht gestartet",
        "Workflow non avviato",
    );
    STAYED = "workflow_refusal.stayed", Names::new(
        "Workflow non avancé",
        "Workflow not advanced",
        "Workflow no avanzado",
        "Workflow nicht weitergegangen",
        "Workflow non avanzato",
    );
}

const OBJECT: Names = Names::new("Porte sur", "About", "Trata de", "Betrifft", "Riguarda");

const PLACES: Column = Column {
    key: "places",
    names: Names::new(
        "Place des cases",
        "Position of the boxes",
        "Posición de las casillas",
        "Position der Kästchen",
        "Posizione delle caselle",
    ),
};

const AUTOMATION_OBJECT: ObjectType = ObjectType {
    name: AUTOMATION,
    names: Names::new(
        "Automatisme",
        "Automation",
        "Automatismo",
        "Automatisierung",
        "Automatismo",
    ),
    table: AUTOMATIONS,
    list: None,
    id: "id",
    title: &["labels"],
    links: &[("module", MODULE)],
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
            key: "object",
            names: OBJECT,
        },
        Column {
            key: "version",
            names: Names::new("Version", "Version", "Versión", "Version", "Versione"),
        },
        Column {
            key: "definition",
            names: Names::new("Contenu", "Content", "Contenido", "Inhalt", "Contenuto"),
        },
        PLACES,
    ],
    archivable: false,
    parts: &[],
    properties: None,
    events: AUTOMATION_EVENTS,
};

/// What the history shows of a run.
const RUN_NAME: Names = Names::new(
    "Automatisme",
    "Automation",
    "Automatismo",
    "Automatisierung",
    "Automatismo",
);
const REASON: Column = Column {
    key: "reason",
    names: Names::new("Raison", "Reason", "Motivo", "Grund", "Motivo"),
};
const OUTCOME: Column = Column {
    key: "outcome",
    names: Names::new("Résultat", "Result", "Resultado", "Ergebnis", "Risultato"),
};
const ENDED: Column = Column {
    key: "ended_at",
    names: Names::new(
        "Terminé le",
        "Ended",
        "Terminado el",
        "Beendet",
        "Terminato il",
    ),
};

const RUN_OBJECT: ObjectType = ObjectType {
    name: RUN,
    names: Names::new(
        "Passage d'un automatisme",
        "Run of an automation",
        "Ejecución de un automatismo",
        "Ausführung einer Automatisierung",
        "Esecuzione di un automatismo",
    ),
    table: RUNS,
    list: None,
    id: "id",
    title: &["labels"],
    links: &[],
    fields: &[
        Column {
            key: "object",
            names: OBJECT,
        },
        Column {
            key: "labels",
            names: RUN_NAME,
        },
        Column {
            key: "by",
            names: Names::new(
                "Déclenché par",
                "Triggered by",
                "Activado por",
                "Ausgelöst durch",
                "Attivato da",
            ),
        },
        Column {
            key: "started_at",
            names: Names::new(
                "Démarré le",
                "Started",
                "Iniciado el",
                "Gestartet",
                "Avviato il",
            ),
        },
        ENDED,
        OUTCOME,
        REASON,
    ],
    archivable: false,
    parts: &[],
    properties: None,
    events: RUN_EVENTS,
};

pub static OBJECTS: [ObjectType; 8] = [
    AUTOMATION_OBJECT,
    RUN_OBJECT,
    ObjectType {
        name: WORKFLOW,
        names: Names::new("Workflow", "Workflow", "Workflow", "Workflow", "Workflow"),
        table: WORKFLOWS,
        list: None,
        id: "id",
        title: &["labels"],
        links: &[("module", MODULE)],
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
                key: "object",
                names: OBJECT,
            },
            Column {
                key: "version",
                names: Names::new("Version", "Version", "Versión", "Version", "Versione"),
            },
            Column {
                key: "definition",
                names: Names::new("Contenu", "Content", "Contenido", "Inhalt", "Contenuto"),
            },
            PLACES,
        ],
        archivable: false,
        parts: &[],
        properties: None,
        events: WORKFLOW_EVENTS,
    },
    ObjectType {
        name: INSTANCE,
        names: Names::new(
            "Fiche dans un workflow",
            "Record in a workflow",
            "Ficha en un workflow",
            "Eintrag in einem Workflow",
            "Scheda in un workflow",
        ),
        table: INSTANCES,
        list: None,
        id: "id",
        title: &["step"],
        links: &[],
        fields: &[
            Column {
                key: "object",
                names: OBJECT,
            },
            Column {
                key: "step",
                names: Names::new("Étape", "Step", "Etapa", "Schritt", "Fase"),
            },
            Column {
                key: "passed",
                names: Names::new(
                    "Étapes passées",
                    "Past steps",
                    "Etapas pasadas",
                    "Vergangene Schritte",
                    "Fasi passate",
                ),
            },
            Column {
                key: "started_at",
                names: Names::new(
                    "Démarré le",
                    "Started",
                    "Iniciado el",
                    "Gestartet",
                    "Avviato il",
                ),
            },
            Column {
                key: "entered_at",
                names: Names::new(
                    "À cette étape depuis",
                    "At this step since",
                    "En esta etapa desde",
                    "In diesem Schritt seit",
                    "In questa fase dal",
                ),
            },
            Column {
                key: "arrived_at",
                names: Names::new(
                    "Arrivée à cette étape",
                    "Arrived at this step",
                    "Llegada a esta etapa",
                    "Ankunft in diesem Schritt",
                    "Arrivo in questa fase",
                ),
            },
            Column {
                key: "late_at",
                names: Names::new(
                    "Signalée en retard le",
                    "Flagged as late",
                    "Señalada con retraso el",
                    "Als verspätet gemeldet",
                    "Segnalata in ritardo il",
                ),
            },
            Column {
                key: "ended_at",
                names: Names::new(
                    "Terminé le",
                    "Ended",
                    "Terminado el",
                    "Beendet",
                    "Terminato il",
                ),
            },
            Column {
                key: "last",
                names: Names::new(
                    "Dernier passage",
                    "Last change",
                    "Último paso",
                    "Letzter Wechsel",
                    "Ultimo passaggio",
                ),
            },
            Column {
                key: "made",
                names: Names::new(
                    "Fiches créées",
                    "Created records",
                    "Fichas creadas",
                    "Erstellte Einträge",
                    "Schede create",
                ),
            },
        ],
        archivable: false,
        parts: &[],
        properties: None,
        events: INSTANCE_EVENTS,
    },
    ObjectType {
        name: FAILURE,
        names: Names::new(
            "Action refusée",
            "Refused action",
            "Acción rechazada",
            "Abgelehnte Aktion",
            "Azione rifiutata",
        ),
        table: FAILURES,
        list: None,
        id: "id",
        title: &["labels"],
        links: &[],
        fields: &[
            Column {
                key: "object",
                names: OBJECT,
            },
            Column {
                key: "labels",
                names: Names::new("Workflow", "Workflow", "Workflow", "Workflow", "Workflow"),
            },
            Column {
                key: "by",
                names: Names::new(
                    "Déclenché par",
                    "Triggered by",
                    "Activado por",
                    "Ausgelöst durch",
                    "Attivato da",
                ),
            },
            Column {
                key: "reason",
                names: Names::new("Raison", "Reason", "Motivo", "Grund", "Motivo"),
            },
            Column {
                key: "failed_at",
                names: Names::new("Le", "On", "El", "Am", "Il"),
            },
        ],
        archivable: false,
        parts: &[],
        properties: None,
        events: FAILURE_EVENTS,
    },
    ObjectType {
        name: REFUSAL,
        names: Names::new(
            "Démarrage refusé",
            "Refused start",
            "Inicio rechazado",
            "Abgelehnter Start",
            "Avvio rifiutato",
        ),
        table: REFUSALS,
        list: None,
        id: "id",
        title: &["labels"],
        links: &[],
        fields: &[
            Column {
                key: "object",
                names: OBJECT,
            },
            Column {
                key: "labels",
                names: Names::new("Workflow", "Workflow", "Workflow", "Workflow", "Workflow"),
            },
            Column {
                key: "by",
                names: Names::new(
                    "Déclenché par",
                    "Triggered by",
                    "Activado por",
                    "Ausgelöst durch",
                    "Attivato da",
                ),
            },
            Column {
                key: "why",
                names: Names::new("Raison", "Reason", "Motivo", "Grund", "Motivo"),
            },
            Column {
                key: "refused_at",
                names: Names::new("Le", "On", "El", "Am", "Il"),
            },
        ],
        archivable: false,
        parts: &[],
        properties: None,
        events: REFUSAL_EVENTS,
    },
    ObjectType {
        name: RECORD,
        names: Names::new(
            "Fiche d'un workflow",
            "Record of a workflow",
            "Ficha de un workflow",
            "Eintrag eines Workflows",
            "Scheda di un workflow",
        ),
        table: RECORDS,
        list: None,
        id: "id",
        title: &["object"],
        links: &[],
        fields: &[
            Column {
                key: "object",
                names: OBJECT,
            },
            Column {
                key: "added_at",
                names: Names::new(
                    "Ajoutée le",
                    "Added",
                    "Añadida el",
                    "Hinzugefügt",
                    "Aggiunta il",
                ),
            },
        ],
        archivable: false,
        parts: &[],
        properties: None,
        // Those of the record in the workflow tell it.
        events: &[],
    },
    ObjectType {
        name: CALL,
        names: Names::new(
            "Appel de service d'un workflow",
            "Service call of a workflow",
            "Llamada a un servicio de un workflow",
            "Dienstaufruf eines Workflows",
            "Chiamata a un servizio di un workflow",
        ),
        table: CALLS,
        list: None,
        id: "id",
        title: &["service"],
        links: &[],
        fields: &[
            Column {
                key: "object",
                names: OBJECT,
            },
            Column {
                key: "labels",
                names: Names::new("Workflow", "Workflow", "Workflow", "Workflow", "Workflow"),
            },
            Column {
                key: "step",
                names: Names::new("Étape", "Step", "Etapa", "Schritt", "Fase"),
            },
            Column {
                key: "service",
                names: Names::new("Service", "Service", "Servicio", "Dienst", "Servizio"),
            },
            Column {
                key: "asked_at",
                names: Names::new(
                    "Demandé le",
                    "Requested",
                    "Solicitado el",
                    "Angefordert",
                    "Richiesto il",
                ),
            },
            Column {
                key: "reason",
                names: Names::new("Raison", "Reason", "Motivo", "Grund", "Motivo"),
            },
            Column {
                key: "failed_at",
                names: Names::new(
                    "Échec le",
                    "Failed",
                    "Fallo el",
                    "Fehlgeschlagen",
                    "Fallito il",
                ),
            },
            Column {
                key: "done_at",
                names: Names::new(
                    "Réussi le",
                    "Succeeded",
                    "Realizado el",
                    "Erfolgreich",
                    "Riuscito il",
                ),
            },
            Column {
                key: "example",
                names: Names::new("Simulé", "Simulated", "Simulado", "Simuliert", "Simulato"),
            },
        ],
        archivable: false,
        parts: &[],
        properties: None,
        events: CALL_EVENTS,
    },
];
