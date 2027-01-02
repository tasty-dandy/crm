//! What the grid of a widget says, for the screens and for the programs.

use crm_kernel::culture::Names;

pub const DATA_NAMES: Names = Names::new("Données", "Data", "Datos", "Daten", "Dati");
pub const WHAT_NAMES: Names = Names::new(
    "Quoi montrer",
    "What to show",
    "Qué mostrar",
    "Was gezeigt wird",
    "Cosa mostrare",
);
pub const STEPS_NAMES: Names = Names::new("Étapes", "Steps", "Pasos", "Schritte", "Passaggi");
pub const DOES_NAMES: Names = Names::new(
    "Ce qu'il déclenche",
    "What it triggers",
    "Lo que desencadena",
    "Was sie auslöst",
    "Che cosa attiva",
);
pub const VALUES_NAMES: Names = Names::new(
    "Ce que l'évènement transmet",
    "What the event carries",
    "Lo que transmite el evento",
    "Was das Ereignis übermittelt",
    "Che cosa trasmette l'evento",
);
pub const VALUES_HELP: Names = Names::new(
    "La fiche affichée et la personne qui clique sont toujours transmises.",
    "The record shown and the person who clicks are always passed on.",
    "La ficha mostrada y la persona que hace clic se transmiten siempre.",
    "Der angezeigte Eintrag und die klickende Person werden immer übermittelt.",
    "La scheda mostrata e la persona che fa clic sono sempre trasmesse.",
);
pub const ROLES_NAMES: Names = Names::new(
    "Qui peut cliquer",
    "Who can click",
    "Quién puede hacer clic",
    "Wer klicken darf",
    "Chi può fare clic",
);
pub const ROLES_HELP: Names = Names::new(
    "Sans rôle coché, tous ceux qui peuvent modifier la fiche. Avec des rôles cochés, eux seuls, même s'ils ne peuvent pas la modifier. Il faut toujours pouvoir voir la fiche. Un administrateur peut toujours cliquer.",
    "With no role ticked, everyone who can change the record. With roles ticked, only they can, even if they cannot change it. One must always be able to see the record. An administrator can always click.",
    "Sin ningún rol marcado, todos los que pueden modificar la ficha. Con roles marcados, solo ellos, aunque no puedan modificarla. Siempre hay que poder ver la ficha. Un administrador siempre puede hacer clic.",
    "Ohne angekreuzte Rolle alle, die den Eintrag ändern dürfen. Mit angekreuzten Rollen nur diese, auch wenn sie ihn nicht ändern dürfen. Man muss den Eintrag immer sehen dürfen. Ein Administrator darf immer klicken.",
    "Senza ruoli selezionati, tutti quelli che possono modificare la scheda. Con ruoli selezionati, solo loro, anche se non possono modificarla. Bisogna sempre poter vedere la scheda. Un amministratore può sempre fare clic.",
);

pub const FORM_NAMES: Names = Names::new("Forme", "Form", "Forma", "Form", "Forma");
pub const FORM_HELP: Names = Names::new(
    "Changer le code, c'est faire une nouvelle version du module, dans un environnement de test.",
    "Changing the code means making a new version of the module, in a test environment.",
    "Cambiar el código es hacer una nueva versión del módulo, en un entorno de prueba.",
    "Wer den Code ändert, erstellt eine neue Version des Moduls, in einer Testumgebung.",
    "Cambiare il codice significa creare una nuova versione del modulo, in un ambiente di test.",
);
pub const OBJECT_NAMES: Names = Names::new("Objet", "Object", "Objeto", "Objekt", "Oggetto");
pub const ONLY_IF: Names = Names::new("Seulement si", "Only if", "Solo si", "Nur wenn", "Solo se");
pub const SORT_NAMES: Names = Names::new("Tri", "Order", "Orden", "Reihenfolge", "Ordine");
pub const SORT_HELP: Names = Names::new(
    "Par « {name} ». Choisissez une colonne pour changer.",
    "By “{name}”. Choose a column to change it.",
    "Por «{name}». Elija una columna para cambiarlo.",
    "Nach „{name}“. Wählen Sie eine Spalte, um sie zu ändern.",
    "Per «{name}». Scelga una colonna per cambiarlo.",
);
pub const DIRECTION_NAMES: Names = Names::new("Sens", "Direction", "Sentido", "Richtung", "Verso");
pub const LIMIT_NAMES: Names = Names::new(
    "Au plus",
    "At most",
    "Como máximo",
    "Höchstens",
    "Al massimo",
);
pub const LIMIT_HELP: Names = Names::new(
    "10 si rien n'est dit, 50 au maximum.",
    "10 when nothing is given, 50 at most.",
    "10 si no se indica nada, 50 como máximo.",
    "10, wenn nichts angegeben ist, höchstens 50.",
    "10 se non si indica niente, 50 al massimo.",
);

/// By kind of information: in one direction, then in the other.
pub const TEXT_ORDERS: [Names; 2] = [
    Names::new(
        "De A à Z",
        "A to Z",
        "De la A a la Z",
        "A bis Z",
        "Dalla A alla Z",
    ),
    Names::new(
        "De Z à A",
        "Z to A",
        "De la Z a la A",
        "Z bis A",
        "Dalla Z alla A",
    ),
];
pub const NUMBER_ORDERS: [Names; 2] = [
    Names::new(
        "Du plus petit au plus grand",
        "Smallest first",
        "De menor a mayor",
        "Aufsteigend",
        "Dal più piccolo",
    ),
    Names::new(
        "Du plus grand au plus petit",
        "Largest first",
        "De mayor a menor",
        "Absteigend",
        "Dal più grande",
    ),
];
pub const DATE_ORDERS: [Names; 2] = [
    Names::new(
        "Du plus ancien au plus récent",
        "Oldest first",
        "De más antiguo a más reciente",
        "Älteste zuerst",
        "Dal meno recente",
    ),
    Names::new(
        "Du plus récent au plus ancien",
        "Newest first",
        "De más reciente a más antiguo",
        "Neueste zuerst",
        "Dal più recente",
    ),
];
pub const BOOLEAN_ORDERS: [Names; 2] = [
    Names::new(
        "D'abord non",
        "No first",
        "Primero no",
        "Nein zuerst",
        "Prima no",
    ),
    Names::new(
        "D'abord oui",
        "Yes first",
        "Primero sí",
        "Ja zuerst",
        "Prima sì",
    ),
];
pub const LISTED_ORDERS: [Names; 2] = [
    Names::new(
        "Dans l'ordre de la liste",
        "In the order of the list",
        "En el orden de la lista",
        "Wie in der Liste",
        "Nell'ordine dell'elenco",
    ),
    Names::new(
        "Dans l'ordre inverse de la liste",
        "In the reverse order of the list",
        "En el orden inverso de la lista",
        "Umgekehrt wie in der Liste",
        "Nell'ordine inverso dell'elenco",
    ),
];

pub const INFORMATION: Names = Names::new(
    "Informations",
    "Information",
    "Información",
    "Informationen",
    "Informazioni",
);
pub const CALCULATIONS: Names = Names::new(
    "Calculs",
    "Calculations",
    "Cálculos",
    "Berechnungen",
    "Calcoli",
);
pub const COUNT: Names = Names::new(
    "Nombre de fiches",
    "Number of records",
    "Número de fichas",
    "Anzahl der Einträge",
    "Numero di schede",
);
pub const SUM: Names = Names::new(
    "Somme : {name}",
    "Sum: {name}",
    "Suma: {name}",
    "Summe: {name}",
    "Somma: {name}",
);
pub const AVERAGE: Names = Names::new(
    "Moyenne : {name}",
    "Average: {name}",
    "Media: {name}",
    "Durchschnitt: {name}",
    "Media: {name}",
);
pub const WORDS: Names = Names::new(
    "Un texte fixe",
    "A fixed text",
    "Un texto fijo",
    "Ein fester Text",
    "Un testo fisso",
);
/// Of a place that holds several things.
pub const WHOLE_HELP: Names = Names::new(
    "La liste complète, dans l'ordre voulu, {max} au plus. Ce qui n'y est pas est retiré.",
    "The whole list, in the order wanted, {max} at most. What is not in it is removed.",
    "La lista completa, en el orden deseado, {max} como máximo. Lo que no está en ella se retira.",
    "Die vollständige Liste in der gewünschten Reihenfolge, höchstens {max}. Was nicht darin steht, wird entfernt.",
    "L'elenco completo, nell'ordine voluto, {max} al massimo. Ciò che non c'è viene tolto.",
);

pub const CLICK_NAMES: Names = Names::new(
    "Au clic",
    "On click",
    "Al hacer clic",
    "Beim Klicken",
    "Al clic",
);
pub const OPENS: Names = Names::new(
    "Ouvrir la fiche",
    "Open the record",
    "Abrir la ficha",
    "Eintrag öffnen",
    "Aprire la scheda",
);
pub const NOTHING: Names = Names::new("Rien", "Nothing", "Nada", "Nichts", "Niente");
pub const ADDS_NAMES: Names = Names::new(
    "Bouton d'ajout",
    "Add button",
    "Botón para añadir",
    "Schaltfläche zum Hinzufügen",
    "Pulsante per aggiungere",
);
pub const ADDS_HELP: Names = Names::new(
    "Il crée une fiche, pour qui en a le droit. Sur la fiche d'un autre objet, elle y est reliée tout de suite : il ne se voit que si le widget passe par un lien direct.",
    "It creates a record, for those who may do so. On the record of another object, the new one is linked to it at once: the button only shows if the widget follows a direct link.",
    "Crea una ficha, para quien tiene permiso. En la ficha de otro objeto, queda vinculada a ella enseguida: solo se ve si el widget pasa por un vínculo directo.",
    "Sie erstellt einen Eintrag, für alle mit dem Recht dazu. Auf dem Eintrag eines anderen Objekts wird der neue sofort damit verknüpft: Sie ist nur zu sehen, wenn das Widget einer direkten Verknüpfung folgt.",
    "Crea una scheda, per chi ne ha il diritto. Sulla scheda di un altro oggetto, la nuova vi è collegata subito: si vede solo se il widget passa per un collegamento diretto.",
);
pub const ADDS_TEXT: Names = Names::new(
    "Texte du bouton",
    "Text of the button",
    "Texto del botón",
    "Text der Schaltfläche",
    "Testo del pulsante",
);
pub const ADDS_EXAMPLE: Names = Names::new(
    "Exemple : Nouveau ticket",
    "Example: New ticket",
    "Ejemplo: Nuevo ticket",
    "Beispiel: Neues Ticket",
    "Esempio: Nuovo ticket",
);

pub const COME_FROM: Names = Names::new(
    "Viennent de",
    "Come from",
    "Vienen de",
    "Kommen von",
    "Vengono da",
);
pub const PER_GUARD: Names = Names::new(
    "Un guard par étape",
    "One guard for each step",
    "Un guard por paso",
    "Ein Guard pro Schritt",
    "Un guard per passaggio",
);
pub const VALUES_OF: Names = Names::new(
    "Les valeurs de « {name} »",
    "The values of “{name}”",
    "Los valores de «{name}»",
    "Die Werte von „{name}“",
    "I valori di «{name}»",
);
pub const LINES_HELP: Names = Names::new(
    "De {min} à {max}, dans l'ordre voulu. Une étape se reconnaît à sa clé ; sans clé, elle est ajoutée. Une étape absente est gardée : la retirer est une action du widget.",
    "From {min} to {max}, in the order wanted. A step is known by its key; without a key, it is added. One that is left out is kept: removing it is an action of the widget.",
    "De {min} a {max}, en el orden deseado. Un paso se reconoce por su clave; sin clave, se añade. Un paso ausente se conserva: retirarlo es una acción del widget.",
    "Von {min} bis {max}, in der gewünschten Reihenfolge. Ein Schritt wird an seinem Schlüssel erkannt; ohne Schlüssel wird er hinzugefügt. Ein fehlender Schritt bleibt: Entfernen ist eine Aktion des Widgets.",
    "Da {min} a {max}, nell'ordine voluto. Un passaggio si riconosce dalla chiave; senza chiave, viene aggiunto. Un passaggio assente resta: toglierlo è un'azione del widget.",
);
pub const KEY_NAMES: Names = Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave");
pub const DONE_IF: Names = Names::new(
    "Faite si",
    "Done if",
    "Hecho si",
    "Erledigt, wenn",
    "Completato se",
);
pub const IN_ORDER: Names = Names::new(
    "Dans l'ordre",
    "In order",
    "En orden",
    "Der Reihe nach",
    "In ordine",
);
pub const IN_ORDER_HELP: Names = Names::new(
    "Une étape n'est faite qu'une fois les précédentes faites.",
    "A step is only done once those before are.",
    "Un paso solo está hecho cuando lo están los anteriores.",
    "Ein Schritt ist erst erledigt, wenn die vorherigen es sind.",
    "Un passaggio è completato solo quando lo sono i precedenti.",
);

pub const EVENT_NAMES: Names = Names::new("Évènement", "Event", "Evento", "Ereignis", "Evento");
pub const NO_EVENT: Names = Names::new(
    "Aucun évènement ici. Créez-en un dans son module, ou dans un module dont il a besoin.",
    "No event here. Create one in its module, or in a module that it needs.",
    "Ningún evento aquí. Cree uno en su módulo, o en un módulo que necesite.",
    "Hier gibt es kein Ereignis. Legen Sie eines in ihrem Modul an oder in einem Modul, das es benötigt.",
    "Nessun evento qui. Ne crei uno nel suo modulo, o in un modulo di cui ha bisogno.",
);
pub const OTHERWISE_NAMES: Names = Names::new(
    "Sinon, afficher",
    "Otherwise, show",
    "Si no, mostrar",
    "Sonst anzeigen",
    "Altrimenti, mostrare",
);
pub const OTHERWISE_HELP: Names = Names::new(
    "Le bouton est grisé, avec cette phrase.",
    "The button is greyed out, with this sentence.",
    "El botón aparece en gris, con esta frase.",
    "Die Schaltfläche ist ausgegraut, mit diesem Satz.",
    "Il pulsante è in grigio, con questa frase.",
);
pub const CONFIRM_NAMES: Names = Names::new(
    "Demander « Êtes-vous sûr ? »",
    "Ask “Are you sure?”",
    "Preguntar «¿Está seguro?»",
    "„Sind Sie sicher?“ fragen",
    "Chiedere «È sicuro?»",
);
pub const CONFIRM_HELP: Names = Names::new(
    "Rien ne se passe tant que la personne n'a pas confirmé.",
    "Nothing happens until the person confirms.",
    "No ocurre nada hasta que la persona confirma.",
    "Es geschieht nichts, solange die Person nicht bestätigt hat.",
    "Non succede nulla finché la persona non conferma.",
);
pub const QUESTION_NAMES: Names = Names::new(
    "Question (facultative)",
    "Question (optional)",
    "Pregunta (opcional)",
    "Frage (optional)",
    "Domanda (facoltativa)",
);
pub const ASKED: Names = Names::new(
    "Demander à la personne",
    "Ask the person",
    "Preguntar a la persona",
    "Die Person fragen",
    "Chiedere alla persona",
);
pub const CONSTANT: Names = Names::new(
    "Valeur fixe",
    "Fixed value",
    "Valor fijo",
    "Fester Wert",
    "Valore fisso",
);
pub const COPIED: Names = Names::new(
    "Copiée d'une fiche",
    "Copied from a record",
    "Copiado de una ficha",
    "Aus einem Eintrag kopiert",
    "Copiato da una scheda",
);
pub const COMPOSED: Names = Names::new(
    "Texte à composer",
    "Text to compose",
    "Texto por componer",
    "Zusammengesetzter Text",
    "Testo da comporre",
);
pub const HOLES_HELP: Names = Names::new(
    "Un trou entre accolades est remplacé par ce que dit la fiche :",
    "A hole between braces is replaced with what the record says:",
    "Un hueco entre llaves se sustituye por lo que dice la ficha:",
    "Eine Lücke in geschweiften Klammern wird durch den Inhalt des Eintrags ersetzt:",
    "Uno spazio tra parentesi graffe è sostituito da ciò che dice la scheda:",
);

pub const CONFIRMED_NAMES: Names = Names::new(
    "Confirmé par la personne",
    "Confirmed by the person",
    "Confirmado por la persona",
    "Von der Person bestätigt",
    "Confermato dalla persona",
);
pub const PLACED_NAMES: Names = Names::new(
    "Où il est placé",
    "Where it is placed",
    "Dónde está colocado",
    "Wo es steht",
    "Dove si trova",
);
pub const NOWHERE: Names = Names::new(
    "Il n'est sur aucune fiche.",
    "It is on no page.",
    "No está en ninguna ficha.",
    "Es steht auf keiner Seite.",
    "Non è su nessuna scheda.",
);
pub const ALL_CHANGE: Names = Names::new(
    "Il est sur {count} fiches. Toutes changeront : {pages}.",
    "It is on {count} pages. All of them will change: {pages}.",
    "Está en {count} fichas. Todas cambiarán: {pages}.",
    "Es steht auf {count} Seiten. Alle ändern sich: {pages}.",
    "È su {count} schede. Cambieranno tutte: {pages}.",
);
pub const SHOWN_ON: Names = Names::new(
    "Il est placé : {pages}. Retirez-le d'abord de là.",
    "It is placed: {pages}. Remove it from there first.",
    "Está colocado: {pages}. Retírelo primero de ahí.",
    "Es steht hier: {pages}. Entfernen Sie es zuerst dort.",
    "È su: {pages}. Lo tolga prima da lì.",
);
/// Pages that the person may not know: for one, then for several.
pub const HIDDEN_PAGES: [Names; 2] = [
    Names::new(
        "1 page que vous ne pouvez pas voir",
        "1 page that you cannot see",
        "1 página que no puede ver",
        "1 Seite, die Sie nicht sehen können",
        "1 pagina che non può vedere",
    ),
    Names::new(
        "{count} pages que vous ne pouvez pas voir",
        "{count} pages that you cannot see",
        "{count} páginas que no puede ver",
        "{count} Seiten, die Sie nicht sehen können",
        "{count} pagine che non può vedere",
    ),
];
pub const LOST: Names = Names::new(
    "Sera perdu : {lost}.",
    "This will be lost: {lost}.",
    "Se perderá: {lost}.",
    "Das geht verloren: {lost}.",
    "Andrà perso: {lost}.",
);
pub const FOR_GOOD: Names = Names::new(
    "On ne pourra pas revenir en arrière.",
    "This cannot be undone.",
    "Esta acción no se puede deshacer.",
    "Das lässt sich nicht rückgängig machen.",
    "L'operazione non si può annullare.",
);
pub const DELETES: Names = Names::new(
    "Supprimer le widget",
    "Delete the widget",
    "Eliminar el widget",
    "Widget löschen",
    "Eliminare il widget",
);
pub const REMOVES_STEP: Names = Names::new(
    "Retirer une étape",
    "Remove a step",
    "Retirar un paso",
    "Schritt entfernen",
    "Togli un passaggio",
);
pub const STEP_NAMES: Names = Names::new("Étape", "Step", "Paso", "Schritt", "Passaggio");

pub const CONTENT_NAMES: Names =
    Names::new("Contenu", "Content", "Contenido", "Inhalt", "Contenuto");
pub const PLACE_NAMES: Names = Names::new("Place", "Place", "Espacio", "Platz", "Spazio");
pub const NAME_NAMES: Names = Names::new("Nom", "Name", "Nombre", "Name", "Nome");
pub const SETTINGS_NAMES: Names = Names::new(
    "Réglages",
    "Settings",
    "Ajustes",
    "Einstellungen",
    "Impostazioni",
);
