//! What is told to people and to programs that build an automation, besides what is said of a
//! workflow: see [`crate::building_words`].

use crm_kernel::culture::Names;

pub const WORKFLOW_OR_AUTOMATION: Names = Names::new(
    "Sans départ, il ne partira que si un workflow ou un autre automatisme le lance, avec « Lancer un automatisme ».",
    "Without a start, it only runs if a workflow or another automation starts it, with “Start an automation”.",
    "Sin inicio, solo se pondrá en marcha si un workflow u otro automatismo lo inicia, con «Lanzar un automatismo».",
    "Ohne Start läuft sie nur, wenn ein Workflow oder eine andere Automatisierung sie mit „Automatisierung starten“ startet.",
    "Senza avvio, partirà solo se un workflow o un altro automatismo lo avvia, con «Lanciare un automatismo».",
);
pub const AUTOMATION_NAME: Names = Names::new(
    "Automatisme",
    "Automation",
    "Automatismo",
    "Automatisierung",
    "Automatismo",
);
pub const STARTS_HELP: Names = Names::new(
    "Chacun peut le lancer. Aucun : un workflow ou un autre automatisme le lance.",
    "Any of them runs it. None: a workflow or another automation starts it.",
    "Cualquiera lo pone en marcha. Ninguno: lo inicia un workflow u otro automatismo.",
    "Jeder startet sie. Keiner: Ein Workflow oder eine andere Automatisierung startet sie.",
    "Ognuno lo fa partire. Nessuno: lo avvia un workflow o un altro automatismo.",
);
pub const BOXES: Names = Names::new("Cases", "Boxes", "Casillas", "Kästchen", "Caselle");
pub const BOXES_HELP: Names = Names::new(
    "Chaque case lance un service. La première est celle par où il commence. Une case absente reste à sa place.",
    "Each box calls a service. The first one is where it starts. A box left out stays where it is.",
    "Cada casilla inicia un servicio. La primera es por donde empieza. Una casilla ausente se queda en su sitio.",
    "Jedes Kästchen ruft einen Dienst auf. Mit dem ersten beginnt sie. Ein fehlendes Kästchen bleibt, wo es ist.",
    "Ogni casella avvia un servizio. La prima è quella da cui comincia. Una casella assente resta dov'è.",
);
pub const ARROWS: Names = Names::new("Flèches", "Arrows", "Flechas", "Pfeile", "Frecce");
pub const ARROWS_HELP: Names = Names::new(
    "Ce qui vient après une case. Une flèche se reconnaît à sa case et à son moment. Sans flèche, il s'arrête là. Une flèche qui revient en arrière dit combien de fois au plus, et la suite.",
    "What comes after a box. An arrow is known by its box and its moment. Without one, it ends there. An arrow that goes back says how many times at most, and what comes next.",
    "Lo que viene después de una casilla. Una flecha se reconoce por su casilla y su momento. Sin flecha, termina ahí. Una flecha que vuelve atrás dice cuántas veces como máximo, y lo que sigue.",
    "Was nach einem Kästchen kommt. Ein Pfeil ist an seinem Kästchen und seinem Zeitpunkt erkennbar. Ohne Pfeil endet sie dort. Ein Pfeil zurück sagt, wie oft höchstens und was danach kommt.",
    "Ciò che viene dopo una casella. Una freccia si riconosce dalla sua casella e dal suo momento. Senza freccia, finisce lì. Una freccia che torna indietro dice quante volte al massimo, e il seguito.",
);
pub const BOX: Names = Names::new("Case", "Box", "Casilla", "Kästchen", "Casella");
pub const WHEN: Names = Names::new("Quand", "When", "Cuándo", "Wann", "Quando");
pub const STARTED: Names = Names::new(
    "Dès le départ",
    "As soon as it starts",
    "En cuanto empieza",
    "Sobald es beginnt",
    "Appena parte",
);
pub const SUCCEEDED: Names = Names::new("Réussi", "Done", "Logrado", "Gelungen", "Riuscito");
pub const FAILED: Names = Names::new("En erreur", "Failed", "Con error", "Fehler", "In errore");
pub const GOES_TO: Names = Names::new(
    "Case d'arrivée",
    "Goes to",
    "Casilla de llegada",
    "Zielkästchen",
    "Casella di arrivo",
);
pub const MAX: Names = Names::new(
    "Combien de fois au plus",
    "How many times at most",
    "Cuántas veces como máximo",
    "Wie oft höchstens",
    "Quante volte al massimo",
);
pub const MAX_HELP: Names = Names::new(
    "Seulement si la flèche revient en arrière, de 1 à 100.",
    "Only if the arrow goes back, from 1 to 100.",
    "Solo si la flecha vuelve atrás, de 1 a 100.",
    "Nur wenn der Pfeil zurückführt, von 1 bis 100.",
    "Solo se la freccia torna indietro, da 1 a 100.",
);
pub const THEN: Names = Names::new(
    "La suite, après ce nombre",
    "What comes next, after that",
    "Lo que sigue, después de ese número",
    "Was danach kommt",
    "Il seguito, dopo questo numero",
);
pub const THEN_HELP: Names = Names::new(
    "La clé d'une case, ou « end » pour s'arrêter.",
    "The key of a box, or “end” to stop.",
    "La clave de una casilla, o «end» para terminar.",
    "Der Schlüssel eines Kästchens oder „end“ zum Beenden.",
    "La chiave di una casella, o «end» per finire.",
);
pub const END: Names = Names::new("Fin", "End", "Fin", "Ende", "Fine");
pub const AFTER_BOX: Names = Names::new(
    "Vient après",
    "Comes after",
    "Viene después de",
    "Kommt nach",
    "Viene dopo",
);
pub const RUNNING: Names = Names::new("En cours", "Running", "En curso", "Laufend", "In corso");

pub const CREATE: Names = Names::new(
    "Créer l'automatisme",
    "Create the automation",
    "Crear el automatismo",
    "Automatisierung erstellen",
    "Crea l'automatismo",
);
pub const CHANGE: Names = Names::new(
    "Modifier l'automatisme",
    "Change the automation",
    "Modificar el automatismo",
    "Automatisierung ändern",
    "Modifica l'automatismo",
);
pub const DELETE: Names = Names::new(
    "Supprimer l'automatisme",
    "Delete the automation",
    "Eliminar el automatismo",
    "Automatisierung löschen",
    "Elimina l'automatismo",
);
pub const ARRANGE: Names = Names::new(
    "Modifier tout l'automatisme",
    "Change the whole automation",
    "Modificar todo el automatismo",
    "Ganze Automatisierung ändern",
    "Modifica tutto l'automatismo",
);
pub const ADD_START: Names = Names::new(
    "Ajouter un départ",
    "Add a start",
    "Añadir un inicio",
    "Start hinzufügen",
    "Aggiungi un avvio",
);
pub const ADD_BOX: Names = Names::new(
    "Ajouter une case",
    "Add a box",
    "Añadir una casilla",
    "Kästchen hinzufügen",
    "Aggiungi una casella",
);
pub const START_HERE: Names = Names::new(
    "Commencer par cette case",
    "Start with this box",
    "Empezar por esta casilla",
    "Mit diesem Kästchen beginnen",
    "Comincia da questa casella",
);
pub const DELETE_BOX: Names = Names::new(
    "Supprimer la case",
    "Delete the box",
    "Eliminar la casilla",
    "Kästchen löschen",
    "Elimina la casella",
);
pub const LINK: Names = Names::new(
    "Relier à une autre case",
    "Link to another box",
    "Enlazar con otra casilla",
    "Mit einem anderen Kästchen verbinden",
    "Collega a un'altra casella",
);
pub const LINK_HELP: Names = Names::new(
    "Une flèche qui part déjà de ce moment est remplacée.",
    "An arrow that already leaves at this moment is replaced.",
    "Una flecha que ya sale en ese momento se sustituye.",
    "Ein Pfeil, der zu diesem Zeitpunkt schon abgeht, wird ersetzt.",
    "Una freccia che parte già in questo momento viene sostituita.",
);
pub const REMOVE_ARROW: Names = Names::new(
    "Retirer la flèche",
    "Remove the arrow",
    "Quitar la flecha",
    "Pfeil entfernen",
    "Togli la freccia",
);

pub const ONE_VERSION: Names = Names::new(
    "Chaque enregistrement crée une version : pour plusieurs changements, envoyez tout en une fois avec « Modifier tout l'automatisme ».",
    "Each save makes a version: for several changes, send them all at once with “Change the whole automation”.",
    "Cada vez que se guarda se crea una versión: para varios cambios, envíelo todo de una vez con «Modificar todo el automatismo».",
    "Jedes Speichern erzeugt eine Version: Mehrere Änderungen auf einmal mit „Ganze Automatisierung ändern“ senden.",
    "Ogni salvataggio crea una versione: per più modifiche, invii tutto insieme con «Modifica tutto l'automatismo».",
);
pub const IS_VERSION: Names = Names::new(
    "C'est la version {version} de l'automatisme.",
    "This is version {version} of the automation.",
    "Es la versión {version} del automatismo.",
    "Das ist Version {version} der Automatisierung.",
    "È la versione {version} dell'automatismo.",
);
pub const FINISH_THERE: Names = Names::new(
    "En cours, et qui finissent sur une version d'avant : {count}.",
    "Running, and finishing on an earlier version: {count}.",
    "En curso, y que terminan en una versión anterior: {count}.",
    "Laufend, und auf einer früheren Version endend: {count}.",
    "In corso, e che finiscono su una versione precedente: {count}.",
);
pub const DELETES: Names = Names::new(
    "Il disparaît de ce module, avec toutes ses cases. En cours : {count}. Ce qui est en cours se finit.",
    "It goes away from this module, with all its boxes. Running: {count}. What is running finishes.",
    "Desaparece de este módulo, con todas sus casillas. En curso: {count}. Lo que está en curso termina.",
    "Sie verschwindet aus diesem Modul, mit allen Kästchen. Laufend: {count}. Was läuft, wird beendet.",
    "Sparisce da questo modulo, con tutte le sue caselle. In corso: {count}. Ciò che è in corso finisce.",
);
pub const DELETES_BOX: Names = Names::new(
    "Ses réglages sont perdus, et les flèches qui y mènent depuis ces cases disparaissent : {names}.",
    "Its settings are lost, and the arrows that lead to it from these boxes go away: {names}.",
    "Se pierden sus ajustes, y desaparecen las flechas que llevan a ella desde estas casillas: {names}.",
    "Seine Einstellungen gehen verloren, und die Pfeile, die von diesen Kästchen zu ihm führen, verschwinden: {names}.",
    "Le sue impostazioni si perdono, e spariscono le frecce che vi portano da queste caselle: {names}.",
);
/// « À vérifier » of the screen: nothing is refused for it.
pub const NOBODY: Names = Names::new(
    "À vérifier : en cas d'erreur, personne ne réagira : {names}.",
    "To check: if they fail, nobody will react: {names}.",
    "Para revisar: en caso de error, nadie reaccionará: {names}.",
    "Zu prüfen: Bei einem Fehler reagiert niemand: {names}.",
    "Da verificare: in caso di errore, nessuno reagirà: {names}.",
);
pub const UNSURE: Names = Names::new(
    "À vérifier : « {box} » se sert du résultat de « {other} », qui peut ne pas avoir eu lieu.",
    "To check: “{box}” uses the result of “{other}”, which may not have been done.",
    "Para revisar: «{box}» usa el resultado de «{other}», que puede no haberse hecho.",
    "Zu prüfen: „{box}“ verwendet das Ergebnis von „{other}“, das vielleicht nicht ausgeführt wurde.",
    "Da verificare: «{box}» usa il risultato di «{other}», che può non essere avvenuto.",
);
/// After it, what can be read there.
pub const HOLES: Names = Names::new(
    "Entre accolades, ce qui se remplit : {record.fields.name}, {record.extended.due|long_date|bientôt} avec sa présentation (uppercase, short_date, long_date, amount) et ce qui s'écrit si c'est vide, {made.box_1.fields.name} pour la fiche créée par une case. De la fiche de l'automatisme :",
    "Between braces, what gets filled in: {record.fields.name}, {record.extended.due|long_date|soon} with its look (uppercase, short_date, long_date, amount) and what is written if it is empty, {made.box_1.fields.name} for the record made by a box. Of the record of the automation:",
    "Entre llaves, lo que se rellena: {record.fields.name}, {record.extended.due|long_date|pronto} con su presentación (uppercase, short_date, long_date, amount) y lo que se escribe si está vacío, {made.box_1.fields.name} para la ficha creada por una casilla. De la ficha del automatismo:",
    "In geschweiften Klammern, was ausgefüllt wird: {record.fields.name}, {record.extended.due|long_date|bald} mit Darstellung (uppercase, short_date, long_date, amount) und dem Text, wenn es leer ist, {made.box_1.fields.name} für den von einem Kästchen erstellten Eintrag. Vom Eintrag der Automatisierung:",
    "Tra parentesi graffe, ciò che si compila: {record.fields.name}, {record.extended.due|long_date|presto} con la presentazione (uppercase, short_date, long_date, amount) e ciò che si scrive se è vuoto, {made.box_1.fields.name} per la scheda creata da una casella. Della scheda dell'automatismo:",
);
