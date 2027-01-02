//! What this module says in every language.

use crm_kernel::culture::Names;

use crate::asking::{CAMPAIGN, CONSENT, PAGE, VERSION};

/// What the program adds to the answers, in the event of a form.
pub const OWN_FIELDS: [(&str, Names); 6] = [
    (
        PAGE,
        Names::new(
            "Formulaire : page d'origine",
            "Form: page of origin",
            "Formulario: página de origen",
            "Formular: Ausgangsseite",
            "Modulo: pagina di origine",
        ),
    ),
    (
        VERSION,
        Names::new(
            "Formulaire : version",
            "Form: version",
            "Formulario: versión",
            "Formular: Version",
            "Modulo: versione",
        ),
    ),
    (
        CONSENT,
        Names::new(
            "Formulaire : accord donné",
            "Form: consent given",
            "Formulario: consentimiento dado",
            "Formular: erteilte Einwilligung",
            "Modulo: consenso dato",
        ),
    ),
    (
        CAMPAIGN[0],
        Names::new(
            "Campagne : source",
            "Campaign: source",
            "Campaña: fuente",
            "Kampagne: Quelle",
            "Campagna: fonte",
        ),
    ),
    (
        CAMPAIGN[1],
        Names::new(
            "Campagne : support",
            "Campaign: medium",
            "Campaña: medio",
            "Kampagne: Medium",
            "Campagna: mezzo",
        ),
    ),
    (
        CAMPAIGN[2],
        Names::new(
            "Campagne : nom",
            "Campaign: name",
            "Campaña: nombre",
            "Kampagne: Name",
            "Campagna: nome",
        ),
    ),
];

pub const ADD: Names = Names::new(
    "Créer un formulaire",
    "Create a form",
    "Crear un formulario",
    "Formular anlegen",
    "Creare un modulo",
);
pub const CHANGE: Names = Names::new(
    "Modifier le formulaire",
    "Change the form",
    "Modificar el formulario",
    "Formular ändern",
    "Modificare il modulo",
);
pub const DELETE: Names = Names::new(
    "Supprimer le formulaire",
    "Delete the form",
    "Eliminar el formulario",
    "Formular löschen",
    "Eliminare il modulo",
);
pub const OPEN: Names = Names::new(
    "Ouvrir au public",
    "Open to the public",
    "Abrir al público",
    "Für alle öffnen",
    "Aprire al pubblico",
);
pub const CLOSE: Names = Names::new(
    "Fermer le formulaire",
    "Close the form",
    "Cerrar el formulario",
    "Formular schließen",
    "Chiudere il modulo",
);
pub const SITES: Names = Names::new(
    "Choisir les sites",
    "Choose the sites",
    "Elegir los sitios",
    "Websites wählen",
    "Scegliere i siti",
);

// What programs are asked. The same words as on the screen, see `web/src/i18n/fr/publicForms.ts`.

pub const OBJECT: Names = Names::new(
    "Fiche visée",
    "Target record",
    "Ficha de destino",
    "Zieldatensatz",
    "Scheda di destinazione",
);
pub const OBJECT_HELP: Names = Names::new(
    "Les fiches que les réponses créent ou complètent. Seulement de ce module et de ceux dont il a besoin.",
    "The records that the answers create or complete. Only of this module and of those that it needs.",
    "Las fichas que las respuestas crean o completan. Solo de este módulo y de los que necesita.",
    "Die Datensätze, die durch die Antworten angelegt oder ergänzt werden. Nur aus diesem Modul und aus denen, die es benötigt.",
    "Le schede che le risposte creano o completano. Solo di questo modulo e di quelli di cui ha bisogno.",
);
pub const RULE: Names = Names::new(
    "Retrouvée par",
    "Found by",
    "Encontrada por",
    "Gefunden über",
    "Trovata tramite",
);
pub const RULE_HELP: Names = Names::new(
    "Une règle de doublon exacte de ces fiches. Une fiche retrouvée n'a que ses champs vides de remplis. Sans règle, chaque envoi crée une fiche.",
    "An exact duplicate rule of these records. A record that is found only has its empty fields filled in. Without a rule, each submission creates a record.",
    "Una regla de duplicado exacta de estas fichas. En una ficha encontrada solo se rellenan los campos vacíos. Sin regla, cada envío crea una ficha.",
    "Eine exakte Dublettenregel dieser Datensätze. Bei einem gefundenen Datensatz werden nur die leeren Felder ausgefüllt. Ohne Regel legt jede Einsendung einen Datensatz an.",
    "Una regola di duplicato esatta di queste schede. In una scheda trovata si compilano solo i campi vuoti. Senza regola, ogni invio crea una scheda.",
);
pub const QUESTIONS: Names = Names::new("Questions", "Questions", "Preguntas", "Fragen", "Domande");
pub const QUESTIONS_HELP: Names = Names::new(
    "Dans l'ordre. Données, elles remplacent toutes celles d'avant.",
    "In order. When given, they replace all the previous ones.",
    "En orden. Si se indican, sustituyen a todas las anteriores.",
    "In dieser Reihenfolge. Wenn angegeben, ersetzen sie alle bisherigen.",
    "In ordine. Se indicate, sostituiscono tutte le precedenti.",
);
pub const FIELD: Names = Names::new("Champ", "Field", "Campo", "Feld", "Campo");
pub const ASKED: Names = Names::new(
    "Question posée",
    "Question asked",
    "Pregunta",
    "Gestellte Frage",
    "Domanda posta",
);
pub const ASKED_HELP: Names = Names::new(
    "Le nom du champ si rien n'est dit.",
    "The name of the field if nothing is said.",
    "El nombre del campo si no se indica nada.",
    "Der Name des Feldes, wenn nichts angegeben ist.",
    "Il nome del campo se non si indica nulla.",
);
pub const HELP: Names = Names::new(
    "Aide affichée dessous",
    "Help shown below",
    "Ayuda mostrada debajo",
    "Hilfe darunter",
    "Aiuto mostrato sotto",
);
pub const REQUIRED: Names = Names::new(
    "Obligatoire",
    "Required",
    "Obligatorio",
    "Pflichtfeld",
    "Obbligatorio",
);
pub const PRESETS: Names = Names::new(
    "Rempli d'office",
    "Filled in automatically",
    "Rellenado automáticamente",
    "Automatisch ausgefüllt",
    "Compilato automaticamente",
);
pub const PRESETS_HELP: Names = Names::new(
    "Ce que chaque fiche reçoit sans qu'on le demande. Jamais à la place de ce qu'elle a déjà. Une valeur vide l'enlève.",
    "What each record is given without being asked. Never instead of what it already has. An empty value removes it.",
    "Lo que recibe cada ficha sin preguntarlo. Nunca en lugar de lo que ya tiene. Un valor vacío lo quita.",
    "Was jeder Datensatz ohne Nachfrage erhält. Nie anstelle dessen, was er schon hat. Ein leerer Wert entfernt es.",
    "Ciò che ogni scheda riceve senza chiederlo. Mai al posto di ciò che ha già. Un valore vuoto lo toglie.",
);
pub const VALUE: Names = Names::new("Valeur", "Value", "Valor", "Wert", "Valore");
pub const LANGUAGES: Names = Names::new(
    "Autres langues",
    "Other languages",
    "Otros idiomas",
    "Weitere Sprachen",
    "Altre lingue",
);
pub const LANGUAGES_HELP: Names = Names::new(
    "En plus de celle de l'entreprise, toujours là.",
    "Besides that of the company, which is always there.",
    "Además del de la empresa, que siempre está.",
    "Zusätzlich zur Sprache des Unternehmens, die immer da ist.",
    "Oltre a quella dell'azienda, sempre presente.",
);
pub const THANKS: Names = Names::new(
    "Message après l'envoi",
    "Message after sending",
    "Mensaje después del envío",
    "Nachricht nach dem Senden",
    "Messaggio dopo l'invio",
);
pub const THE_PAGE: Names = Names::new(
    "Page ouverte après l'envoi",
    "Page opened after sending",
    "Página abierta después del envío",
    "Seite nach dem Senden",
    "Pagina aperta dopo l'invio",
);
pub const THE_PAGE_HELP: Names = Names::new(
    "À la place du message : une adresse qui commence par https://.",
    "Instead of the message: an address that starts with https://.",
    "En lugar del mensaje: una dirección que empieza por https://.",
    "Anstelle der Nachricht: eine Adresse, die mit https:// beginnt.",
    "Al posto del messaggio: un indirizzo che inizia con https://.",
);
pub const CLOSED: Names = Names::new(
    "Message quand il est fermé",
    "Message while it is closed",
    "Mensaje cuando está cerrado",
    "Nachricht, wenn es geschlossen ist",
    "Messaggio quando è chiuso",
);
pub const CONSENT_TEXT: Names = Names::new(
    "Accord demandé",
    "Consent asked for",
    "Consentimiento solicitado",
    "Erbetene Einwilligung",
    "Consenso richiesto",
);
pub const CONSENT_TEXT_HELP: Names = Names::new(
    "Le texte d'une case à cocher. Il est gardé, avec la date, dans l'évènement de chaque envoi. Vide : rien n'est demandé.",
    "The text of a checkbox. It is kept, with the date, in the event of each submission. Empty: nothing is asked.",
    "El texto de una casilla. Se guarda, con la fecha, en el evento de cada envío. Vacío: no se pide nada.",
    "Der Text eines Kontrollkästchens. Er wird mit dem Datum im Ereignis jeder Einsendung aufbewahrt. Leer: Es wird nichts erbeten.",
    "Il testo di una casella. Viene conservato, con la data, nell'evento di ogni invio. Vuoto: non si chiede nulla.",
);
pub const CONSENT_REQUIRED: Names = Names::new(
    "Accord obligatoire pour envoyer",
    "Consent required to send",
    "Consentimiento obligatorio para enviar",
    "Einwilligung zum Senden erforderlich",
    "Consenso obbligatorio per inviare",
);
pub const KEEP_CAMPAIGN: Names = Names::new(
    "Garder la campagne d'origine",
    "Keep the campaign of origin",
    "Conservar la campaña de origen",
    "Ursprungskampagne speichern",
    "Conservare la campagna di origine",
);
pub const KEEP_CAMPAIGN_HELP: Names = Names::new(
    "utm_source, utm_medium et utm_campaign, lus dans l'adresse de la page.",
    "utm_source, utm_medium and utm_campaign, read in the address of the page.",
    "utm_source, utm_medium y utm_campaign, leídos en la dirección de la página.",
    "utm_source, utm_medium und utm_campaign, aus der Adresse der Seite gelesen.",
    "utm_source, utm_medium e utm_campaign, letti nell'indirizzo della pagina.",
);
pub const EVENT: Names = Names::new(
    "Évènement envoyé",
    "Event sent",
    "Evento enviado",
    "Gesendetes Ereignis",
    "Evento inviato",
);
pub const MADE: Names = Names::new(
    "Le formulaire est créé, fermé : une personne l'ouvre au public depuis sa page.",
    "The form is created, closed: a person opens it to the public from its page.",
    "El formulario se ha creado, cerrado: una persona lo abre al público desde su página.",
    "Das Formular ist angelegt und geschlossen: Eine Person öffnet es auf seiner Seite für alle.",
    "Il modulo è stato creato, chiuso: una persona lo apre al pubblico dalla sua pagina.",
);
pub const LACKS: Names = Names::new(
    "Une nouvelle fiche a besoin de ces champs, que le formulaire ne demande pas comme obligatoires et ne remplit pas : {fields}. Ses envois attendront que quelqu'un corrige.",
    "A new record needs these fields, which the form neither asks for as required nor fills in: {fields}. Its submissions will wait for someone to correct it.",
    "Una ficha nueva necesita estos campos, que el formulario no pide como obligatorios ni rellena: {fields}. Sus envíos esperarán a que alguien lo corrija.",
    "Ein neuer Datensatz benötigt diese Felder, die das Formular weder als Pflichtfeld abfragt noch ausfüllt: {fields}. Seine Einsendungen warten, bis jemand das korrigiert.",
    "Una nuova scheda ha bisogno di questi campi, che il modulo non chiede come obbligatori né compila: {fields}. I suoi invii attenderanno che qualcuno corregga.",
);
pub const GOES_AWAY: Names = Names::new(
    "Son adresse ne mènera plus à rien. Les fiches et le journal ne changent pas.",
    "Its address will no longer lead anywhere. The records and the journal do not change.",
    "Su dirección dejará de llevar a ningún sitio. Las fichas y el diario no cambian.",
    "Seine Adresse führt dann nirgendwohin mehr. Die Datensätze und das Protokoll ändern sich nicht.",
    "Il suo indirizzo non porterà più a nulla. Le schede e il registro non cambiano.",
);
