//! What programs read about the services written in Rust.

use crm_kernel::culture::Names;

pub const ADD: Names = Names::new(
    "Ajouter un service en Rust",
    "Add a service in Rust",
    "Añadir un servicio en Rust",
    "Dienst in Rust hinzufügen",
    "Aggiungere un servizio in Rust",
);
pub const LOOK_UP: Names = Names::new(
    "Voir ce que contient un paquet de services en Rust",
    "See what a package of services in Rust holds",
    "Ver qué contiene un paquete de servicios en Rust",
    "Ansehen, was ein Paket mit Diensten in Rust enthält",
    "Vedere che cosa contiene un pacchetto di servizi in Rust",
);
pub const SEE_CHANGES: Names = Names::new(
    "Voir ce qui change avec une autre version",
    "See what changes with another version",
    "Ver qué cambia con otra versión",
    "Ansehen, was sich mit einer anderen Version ändert",
    "Vedere che cosa cambia con un'altra versione",
);
pub const REGISTRY: Names = Names::new("Registre", "Registry", "Registro", "Registry", "Registro");
pub const PACKAGE: Names = Names::new("Paquet", "Package", "Paquete", "Paket", "Pacchetto");
pub const PACKAGE_HELP: Names = Names::new(
    "Son nom dans le registre, comme calculate-price.",
    "Its name in the registry, such as calculate-price.",
    "Su nombre en el registro, como calculate-price.",
    "Sein Name in der Registry, etwa calculate-price.",
    "Il suo nome nel registro, come calculate-price.",
);
pub const VERSION: Names = Names::new("Version", "Version", "Versión", "Version", "Versione");
pub const VERSION_HELP: Names = Names::new(
    "Comme 1.4.0. C'est toujours celle-là qui sera appelée.",
    "Such as 1.4.0. It is always this one that will be called.",
    "Como 1.4.0. Siempre se llamará a esta.",
    "Etwa 1.4.0. Es wird immer genau diese aufgerufen.",
    "Come 1.4.0. Sarà sempre chiamata questa.",
);
pub const VERSION_SEEN: Names = Names::new(
    "Vide : la plus récente.",
    "Empty: the newest one.",
    "Vacío: la más reciente.",
    "Leer: die neueste.",
    "Vuoto: la più recente.",
);
pub const SERVICE: Names = Names::new("Service", "Service", "Servicio", "Dienst", "Servizio");
pub const SERVICE_HELP: Names = Names::new(
    "La clé d'un service du paquet. Inutile s'il n'en contient qu'un.",
    "The key of a service of the package. Not needed if it only holds one.",
    "La clave de un servicio del paquete. No hace falta si solo contiene uno.",
    "Der Schlüssel eines Dienstes im Paket. Nicht nötig, wenn es nur einen enthält.",
    "La chiave di un servizio del pacchetto. Non serve se ne contiene uno solo.",
);
pub const VERSIONS: Names =
    Names::new("Versions", "Versions", "Versiones", "Versionen", "Versioni");
pub const SERVICES: Names = Names::new("Services", "Services", "Servicios", "Dienste", "Servizi");
pub const DESCRIPTION: Names = Names::new(
    "Description",
    "Description",
    "Descripción",
    "Beschreibung",
    "Descrizione",
);
pub const TAKES: Names = Names::new("Il reçoit", "It takes", "Recibe", "Er erhält", "Riceve");
pub const GIVES: Names = Names::new(
    "Il rend",
    "It gives",
    "Devuelve",
    "Er liefert",
    "Restituisce",
);
pub const REFUSALS: Names = Names::new(
    "Refus possibles",
    "Possible refusals",
    "Rechazos posibles",
    "Mögliche Ablehnungen",
    "Rifiuti possibili",
);
pub const REFUSAL: Names = Names::new("Refus", "Refusal", "Rechazo", "Ablehnung", "Rifiuto");
pub const CHANGE: Names = Names::new("Changement", "Change", "Cambio", "Änderung", "Modifica");
pub const WHERE: Names = Names::new("Où", "Where", "Dónde", "Wo", "Dove");
pub const TO_COMPLETE: Names = Names::new(
    "À compléter ensuite",
    "To complete afterwards",
    "A completar después",
    "Danach zu ergänzen",
    "Da completare dopo",
);
pub const DURATION: Names = Names::new(
    "Durée (ms)",
    "Duration (ms)",
    "Duración (ms)",
    "Dauer (ms)",
    "Durata (ms)",
);
pub const AMOUNT: Names = Names::new("Montant", "Amount", "Importe", "Betrag", "Importo");
pub const PERCENTAGE: Names = Names::new(
    "Pourcentage",
    "Percentage",
    "Porcentaje",
    "Prozentsatz",
    "Percentuale",
);
pub const CHOICE: Names = Names::new(
    "Liste de choix",
    "List of choices",
    "Lista de opciones",
    "Auswahlliste",
    "Elenco di scelte",
);
pub const ADDED: Names = Names::new("Nouveau", "New", "Nuevo", "Neu", "Nuovo");
pub const REMOVED: Names = Names::new("Retiré", "Removed", "Retirado", "Entfernt", "Rimosso");
pub const OTHER_TYPE: Names = Names::new(
    "Autre type",
    "Another type",
    "Otro tipo",
    "Anderer Typ",
    "Altro tipo",
);
pub const NOW_REQUIRED: Names = Names::new(
    "Devient obligatoire",
    "Becomes required",
    "Pasa a ser obligatorio",
    "Wird erforderlich",
    "Diventa obbligatorio",
);
pub const NOW_OPTIONAL: Names = Names::new(
    "Devient facultatif",
    "Becomes optional",
    "Pasa a ser opcional",
    "Wird optional",
    "Diventa facoltativo",
);
pub const CHOICES_ADDED: Names = Names::new(
    "Nouveaux choix",
    "New choices",
    "Nuevas opciones",
    "Neue Auswahlwerte",
    "Nuove scelte",
);
pub const CHOICES_REMOVED: Names = Names::new(
    "Choix retirés",
    "Choices removed",
    "Opciones retiradas",
    "Entfernte Auswahlwerte",
    "Scelte rimosse",
);
pub const COMPLETE: Names = Names::new(
    "Le service demande maintenant une information de plus. À compléter avant la mise en production : {names}.",
    "The service now asks for something more. To complete before going to production: {names}.",
    "El servicio pide ahora un dato más. A completar antes de la puesta en producción: {names}.",
    "Der Dienst verlangt jetzt eine weitere Angabe. Vor der Produktivsetzung zu ergänzen: {names}.",
    "Il servizio chiede ora un'informazione in più. Da completare prima della messa in produzione: {names}.",
);
