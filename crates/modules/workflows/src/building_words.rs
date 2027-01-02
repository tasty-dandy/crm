//! What a program reads when it builds a workflow: the words of the screen, and what the
//! screen shows without saying it.

use crm_kernel::culture::Names;

pub const NAME: Names = Names::new("Nom", "Name", "Nombre", "Name", "Nome");
pub const KEY: Names = Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave");
pub const KEY_HELP: Names = Names::new(
    "Sans clé, c'est un ajout. Avec celle de quelque chose qui existe, c'est ce qui change : ce que vous ne dites pas reste.",
    "Without a key, it is added. With the key of something there, that is what changes: whatever you leave out stays.",
    "Sin clave, se añade. Con la de algo que existe, es lo que cambia: lo que no diga se queda.",
    "Ohne Schlüssel wird es hinzugefügt. Mit dem Schlüssel von etwas Vorhandenem wird dieses geändert: Was Sie weglassen, bleibt.",
    "Senza chiave, si aggiunge. Con quella di qualcosa che esiste, è ciò che cambia: quello che non dice resta.",
);
pub const NEW_KEY_HELP: Names = Names::new(
    "Faite avec le nom anglais si vous ne la donnez pas. Une nouvelle clé est un ajout. Elle ne change plus ensuite.",
    "Made from the English name if you do not give it. A new key is an addition. It never changes afterwards.",
    "Se crea con el nombre en inglés si no la da. Una clave nueva es un añadido. Después no cambia.",
    "Entsteht aus dem englischen Namen, wenn Sie keinen angeben. Ein neuer Schlüssel fügt etwas hinzu. Er ändert sich danach nicht mehr.",
    "Creata dal nome inglese se non la dà. Una chiave nuova è un'aggiunta. Dopo non cambia più.",
);
pub const ABOUT: Names = Names::new("Porte sur", "About", "Trata de", "Betrifft", "Riguarda");
pub const ABOUT_HELP: Names = Names::new(
    "Les fiches qui le suivent. Ne change plus ensuite.",
    "The records that follow it. It never changes afterwards.",
    "Las fichas que lo siguen. Después no cambia.",
    "Die Einträge, die ihm folgen. Ändert sich danach nicht mehr.",
    "Le schede che lo seguono. Dopo non cambia più.",
);
pub const MULTIPLE: Names = Names::new(
    "Peut être créé plusieurs fois sur une même fiche",
    "Can be created several times on the same record",
    "Puede crearse varias veces en una misma ficha",
    "Kann mehrmals für denselben Eintrag entstehen",
    "Può essere creato più volte su una stessa scheda",
);
pub const VERSION: Names = Names::new("Version", "Version", "Versión", "Version", "Versione");
pub const IN_PROGRESS: Names = Names::new(
    "Fiches en cours",
    "Records in progress",
    "Fichas en curso",
    "Laufende Einträge",
    "Schede in corso",
);
pub const WORKFLOW: Names = Names::new("Workflow", "Workflow", "Workflow", "Workflow", "Workflow");

pub const STARTS: Names = Names::new("Départs", "Starts", "Inicios", "Starts", "Avvii");
pub const STARTS_HELP: Names = Names::new(
    "Ce qui fait démarrer le workflow. Un départ suffit. Ceux que vous ne donnez pas restent.",
    "What starts the workflow. One start is enough. Those that you leave out stay.",
    "Lo que inicia el workflow. Basta con un inicio. Los que no dé se quedan.",
    "Was den Workflow startet. Ein Start genügt. Die, die Sie weglassen, bleiben.",
    "Ciò che avvia il workflow. Basta un avvio. Quelli che non dà restano.",
);
pub const STEPS: Names = Names::new("Étapes", "Steps", "Etapas", "Schritte", "Fasi");
pub const STEPS_HELP: Names = Names::new(
    "La première est celle où le workflow commence. Chaque autre doit être l'arrivée de quelque chose. L'ordre donné est gardé, et celles que vous ne donnez pas restent.",
    "The workflow begins at the first one. Something has to lead to each of the others. The order given is kept, and those that you leave out stay.",
    "El workflow empieza en la primera. Algo debe llevar a cada una de las demás. Se mantiene el orden dado, y las que no dé se quedan.",
    "Der Workflow beginnt beim ersten. Zu jedem anderen muss etwas führen. Die angegebene Reihenfolge bleibt, und die, die Sie weglassen, bleiben.",
    "Il workflow comincia dalla prima. Qualcosa deve portare a ognuna delle altre. L'ordine dato è mantenuto, e quelle che non dà restano.",
);
pub const WAYS: Names = Names::new(
    "Ce qui peut arriver",
    "What can happen",
    "Lo que puede ocurrir",
    "Was passieren kann",
    "Che cosa può succedere",
);
pub const CASES: Names = Names::new("Cas", "Cases", "Casos", "Fälle", "Casi");
pub const WAYS_HELP: Names = Names::new(
    "Une ligne par cas. Avec « event », c'est un évènement ; avec seulement « awaits », la fiche avance seule une fois les autres prêtes. Le premier cas dont le guard est rempli donne l'étape, et celui sans guard passe en dernier. Pour qu'une personne clique, placer sur la page un widget « Bouton » qui déclenche l'évènement : un bouton déjà réglé ici se modifie encore, aucun ne s'ajoute.",
    "One line for each case. With “event”, it is an event; with only “awaits”, the record goes on by itself once the others are ready. The first case whose guard is met gives the step, and the one without a guard comes last. For someone to click, place a “Button” widget that sends the event on the page: a button already set here can still change, and none is added.",
    "Una línea por caso. Con «event», es un evento; solo con «awaits», la ficha avanza sola cuando las demás están listas. El primer caso cuyo guard se cumple da la etapa, y el que no tiene guard va el último. Para que alguien haga clic, coloque en la página un widget «Botón» que active el evento: un botón ya configurado aquí aún se puede modificar, y no se añade ninguno.",
    "Eine Zeile pro Fall. Mit „event“ ist es ein Ereignis; nur mit „awaits“ geht der Eintrag von selbst weiter, sobald die anderen bereit sind. Der erste Fall mit erfülltem Guard bestimmt den Schritt, der ohne Guard kommt zuletzt. Damit jemand klicken kann, setzen Sie ein Widget „Schaltfläche“, das das Ereignis auslöst, auf die Seite: Eine hier schon eingestellte Schaltfläche lässt sich noch ändern, neue kommen nicht hinzu.",
    "Una riga per caso. Con «event» è un evento; solo con «awaits», la scheda avanza da sola quando le altre sono pronte. Il primo caso il cui guard è soddisfatto dà la fase, e quello senza guard viene per ultimo. Perché qualcuno possa fare clic, collocare nella pagina un widget «Pulsante» che attivi l'evento: un pulsante già impostato qui si può ancora modificare, e non se ne aggiungono.",
);
pub const ACTIONS: Names = Names::new("Actions", "Actions", "Acciones", "Aktionen", "Azioni");
pub const ACTIONS_HELP: Names = Names::new(
    "Ce que chaque étape fait, dans l'ordre. D'où viennent leurs valeurs se dit dans « values ».",
    "What each step does, in order. Where their values come from is said in “values”.",
    "Lo que hace cada etapa, en orden. De dónde vienen sus valores se dice en «values».",
    "Was jeder Schritt tut, der Reihe nach. Woher die Werte kommen, steht in „values“.",
    "Ciò che fa ogni fase, in ordine. Da dove vengono i valori si dice in «values».",
);
pub const VALUES: Names = Names::new(
    "D'où viennent les valeurs",
    "Where the values come from",
    "De dónde vienen los valores",
    "Woher die Werte kommen",
    "Da dove vengono i valori",
);
pub const VALUES_HELP: Names = Names::new(
    "Une ligne par champ rempli. « value » seul : toujours cette valeur. « source » seul : copiée de là, ou la fiche elle-même pour un lien. « days » avec « since » ou « source » : une date. « text » : un texte avec des trous ; avec « guard », une ligne par cas, puis une sans guard pour les autres. « team » avec « way » : quelqu'un de cette équipe ; « guard » dit alors quelles fiches compter. Une ligne sans rien d'autre que le champ et « value » vide le laisse vide.",
    "One line for each field filled in. “value” alone: always this value. “source” alone: copied from there, or the record itself for a link. “days” with “since” or “source”: a date. “text”: a text with holes; with “guard”, one line for each case, then one without a guard for the others. “team” with “way”: someone of this team; “guard” then says which records count. A line with nothing but the field and an empty “value” leaves it empty.",
    "Una línea por campo rellenado. Solo «value»: siempre ese valor. Solo «source»: copiado de ahí, o la propia ficha para un enlace. «days» con «since» o «source»: una fecha. «text»: un texto con huecos; con «guard», una línea por caso y luego una sin guard para los demás. «team» con «way»: alguien de ese equipo; «guard» dice entonces qué fichas cuentan. Una línea con solo el campo y «value» vacío lo deja vacío.",
    "Eine Zeile pro ausgefülltem Feld. Nur „value“: immer dieser Wert. Nur „source“: von dort kopiert, oder der Eintrag selbst bei einer Verknüpfung. „days“ mit „since“ oder „source“: ein Datum. „text“: ein Text mit Lücken; mit „guard“ eine Zeile pro Fall, dann eine ohne Guard für die übrigen. „team“ mit „way“: jemand aus diesem Team; „guard“ sagt dann, welche Einträge zählen. Eine Zeile nur mit dem Feld und leerem „value“ lässt es leer.",
    "Una riga per campo compilato. Solo «value»: sempre questo valore. Solo «source»: copiato da lì, o la scheda stessa per un collegamento. «days» con «since» o «source»: una data. «text»: un testo con spazi da riempire; con «guard», una riga per caso, poi una senza guard per gli altri. «team» con «way»: qualcuno di questo team; «guard» dice allora quali schede contare. Una riga con solo il campo e «value» vuoto lo lascia vuoto.",
);
pub const VALUES_LATER: Names = Names::new(
    "Décrivez de nouveau avec le service et son contexte pour avoir ses champs, et d'où chacun peut venir.",
    "Describe it again with the service and its context to have its fields, and where each can come from.",
    "Descríbala de nuevo con el servicio y su contexto para tener sus campos y de dónde puede venir cada uno.",
    "Erneut mit dem Dienst und seinem Kontext beschreiben, um seine Felder zu erhalten und woher jedes kommen kann.",
    "La descriva di nuovo con il servizio e il suo contesto per avere i suoi campi e da dove può venire ognuno.",
);
pub const REQUIRED: Names = Names::new(
    "obligatoire",
    "required",
    "obligatorio",
    "erforderlich",
    "obbligatorio",
);

pub const EVENT: Names = Names::new("Évènement", "Event", "Evento", "Ereignis", "Evento");
pub const WITHIN_REACH: Names = Names::new(
    "Seulement de ce module et de ceux dont il a besoin. Pour un autre, faites d'abord « Modifier le module », dans « A besoin de ».",
    "Only of this module and of those that it needs. For another one, first use “Change the module”, in “Needs”.",
    "Solo de este módulo y de los que necesita. Para otro, use primero «Modificar el módulo», en «Necesita».",
    "Nur aus diesem Modul und aus denen, die es benötigt. Für ein anderes zuerst „Modul ändern“ verwenden, unter „Benötigt“.",
    "Solo di questo modulo e di quelli di cui ha bisogno. Per un altro, usi prima «Modifica il modulo», in «Ha bisogno di».",
);
pub const GUARD: Names = Names::new(
    "Si (facultatif)",
    "If (optional)",
    "Si (opcional)",
    "Wenn (optional)",
    "Se (facoltativo)",
);
pub const GUARD_HELP: Names = Names::new(
    "Un guard sur la fiche suivie, ou sur l'évènement. Vide : toujours.",
    "A guard about the record followed, or about the event. Empty: always.",
    "Un guard sobre la ficha seguida, o sobre el evento. Vacío: siempre.",
    "Ein Guard über den verfolgten Eintrag oder das Ereignis. Leer: immer.",
    "Un guard sulla scheda seguita, o sull'evento. Vuoto: sempre.",
);
pub const CHANGED: Names = Names::new(
    "Quel champ change (facultatif)",
    "Which field changes (optional)",
    "Qué campo cambia (opcional)",
    "Welches Feld sich ändert (optional)",
    "Quale campo cambia (facoltativo)",
);
pub const CHANGED_HELP: Names = Names::new(
    "Seulement pour la modification d'une fiche. Ceux de la fiche suivie : {names}.",
    "Only for the change of a record. Those of the record followed: {names}.",
    "Solo para la modificación de una ficha. Los de la ficha seguida: {names}.",
    "Nur für die Änderung eines Eintrags. Die des verfolgten Eintrags: {names}.",
    "Solo per la modifica di una scheda. Quelli della scheda seguita: {names}.",
);
/// Before the object is chosen.
pub const CHANGED_LATER: Names = Names::new(
    "Seulement pour la modification d'une fiche.",
    "Only for the change of a record.",
    "Solo para la modificación de una ficha.",
    "Nur für die Änderung eines Eintrags.",
    "Solo per la modifica di una scheda.",
);
pub const FROM: Names = Names::new(
    "Passe de",
    "Goes from",
    "Pasa de",
    "Wechselt von",
    "Passa da",
);
pub const TO: Names = Names::new("à", "to", "a", "zu", "a");
pub const ANY_VALUE: Names = Names::new(
    "Vide : n'importe quelle valeur.",
    "Empty: any value.",
    "Vacío: cualquier valor.",
    "Leer: beliebiger Wert.",
    "Vuoto: qualsiasi valore.",
);
pub const FOLLOWS: Names = Names::new(
    "Quelle fiche suit",
    "Which record follows",
    "Qué ficha sigue",
    "Welcher Eintrag folgt",
    "Quale scheda segue",
);
pub const FOLLOWS_HELP: Names = Names::new(
    "Seulement pour un évènement de l'entreprise, ou d'un autre objet : par type de fiche d'où il vient, où est celle qui suit ce workflow. « record » est cette fiche elle-même, « record.main_account » celle où mène son lien. Exemple : account=record, contact=record.main_account.",
    "Only for an event of the company, or of another object: for each type of record that it comes from, where the one that follows this workflow is. “record” is that record itself, “record.main_account” the one that its link leads to. Example: account=record, contact=record.main_account.",
    "Solo para un evento de la empresa, o de otro objeto: por cada tipo de ficha de la que viene, dónde está la que sigue este workflow. «record» es esa ficha, «record.main_account» aquella a la que lleva su enlace. Ejemplo: account=record, contact=record.main_account.",
    "Nur für ein Ereignis des Unternehmens oder eines anderen Objekts: je Eintragstyp, von dem es kommt, wo der Eintrag ist, der diesem Workflow folgt. „record“ ist dieser Eintrag selbst, „record.main_account“ der, zu dem seine Verknüpfung führt. Beispiel: account=record, contact=record.main_account.",
    "Solo per un evento dell'azienda, o di un altro oggetto: per ogni tipo di scheda da cui viene, dov'è quella che segue questo workflow. «record» è quella scheda, «record.main_account» quella a cui porta il suo collegamento. Esempio: account=record, contact=record.main_account.",
);

pub const FIELDS: Names = Names::new(
    "Champs à remplir",
    "Fields to fill in",
    "Campos por rellenar",
    "Auszufüllende Felder",
    "Campi da compilare",
);
pub const EXPIRES_AFTER: Names = Names::new(
    "Cette étape expire après",
    "This step expires after",
    "Esta etapa caduca después de",
    "Dieser Schritt läuft ab nach",
    "Questa fase scade dopo",
);
pub const EXPIRES_HELP: Names = Names::new(
    "Comptée depuis l'entrée dans l'étape. Vide : elle n'expire jamais.",
    "Counted from when the record enters the step. Empty: it never expires.",
    "Se cuenta desde la entrada en la etapa. Vacío: nunca caduca.",
    "Gezählt ab dem Eintritt in den Schritt. Leer: Er läuft nie ab.",
    "Contata dall'ingresso nella fase. Vuoto: non scade mai.",
);
pub const UNIT: Names = Names::new("Unité", "Unit", "Unidad", "Einheit", "Unità");
pub const MINUTES: Names = Names::new("minutes", "minutes", "minutos", "Minuten", "minuti");
pub const HOURS: Names = Names::new("heures", "hours", "horas", "Stunden", "ore");
pub const DAYS: Names = Names::new("jours", "days", "días", "Tage", "giorni");
pub const EXPIRES_TO: Names = Names::new(
    "Étape après expiration",
    "Step after it expires",
    "Etapa después de caducar",
    "Schritt nach Ablauf",
    "Fase dopo la scadenza",
);
pub const NORMAL: Names = Names::new(
    "Normal jusqu'à",
    "Normal up to",
    "Normal hasta",
    "Normal bis zu",
    "Normale fino a",
);
pub const NORMAL_HELP: Names = Names::new(
    "Au-delà, la fiche est signalée en retard, sans changer d'étape. Vide : jamais signalée.",
    "Beyond that, the record is flagged as late and stays at its step. Empty: never flagged.",
    "Más allá, la ficha se señala con retraso, sin cambiar de etapa. Vacío: nunca se señala.",
    "Danach wird der Eintrag als verspätet gemeldet, bleibt aber im Schritt. Leer: nie gemeldet.",
    "Oltre, la scheda è segnalata in ritardo, senza cambiare fase. Vuoto: mai segnalata.",
);

pub const STEP: Names = Names::new("Étape", "Step", "Etapa", "Schritt", "Fase");
pub const BUTTON: Names = Names::new("Bouton", "Button", "Botón", "Schaltfläche", "Pulsante");
pub const BUTTON_HELP: Names = Names::new(
    "Clé du bouton dont cette ligne est un cas de plus : celle d'un bouton de l'étape, ou une nouvelle.",
    "Key of the button that this line is one more case of: that of a button of the step, or a new one.",
    "Clave del botón del que esta línea es un caso más: la de un botón de la etapa, o una nueva.",
    "Schlüssel der Schaltfläche, von der diese Zeile ein weiterer Fall ist: eine des Schritts oder eine neue.",
    "Chiave del pulsante di cui questa riga è un caso in più: quella di un pulsante della fase, o una nuova.",
);
pub const BUTTON_TEXT: Names = Names::new(
    "Texte du bouton",
    "Text of the button",
    "Texto del botón",
    "Text der Schaltfläche",
    "Testo del pulsante",
);
pub const CONFIRM: Names = Names::new(
    "Demander confirmation",
    "Ask for confirmation",
    "Pedir confirmación",
    "Bestätigung verlangen",
    "Chiedere conferma",
);
pub const QUESTION: Names = Names::new(
    "Question posée",
    "Question asked",
    "Pregunta",
    "Gestellte Frage",
    "Domanda posta",
);
pub const ASKS: Names = Names::new("Demander", "Ask for", "Pedir", "Abfragen", "Chiedere");
pub const ASKS_HELP: Names = Names::new(
    "Les champs de la fiche à remplir avant qu'elle passe, dans l'ordre. Pour un bouton seulement.",
    "The fields of the record to fill in before it goes on, in order. Only for a button.",
    "Los campos de la ficha que se rellenan antes de que pase, en orden. Solo para un botón.",
    "Die Felder des Eintrags, die vor dem Wechsel auszufüllen sind, der Reihe nach. Nur für eine Schaltfläche.",
    "I campi della scheda da compilare prima che passi, in ordine. Solo per un pulsante.",
);
pub const ASKS_REQUIRED: Names = Names::new(
    "Demander : champs obligatoires",
    "Ask for: required fields",
    "Pedir: campos obligatorios",
    "Abfragen: Pflichtfelder",
    "Chiedere: campi obbligatori",
);
pub const ASKS_FILLED: Names = Names::new(
    "Demander : déjà remplis avec leur valeur",
    "Ask for: already filled in with their value",
    "Pedir: ya rellenados con su valor",
    "Abfragen: bereits mit ihrem Wert ausgefüllt",
    "Chiedere: già compilati con il loro valore",
);
pub const ROLES: Names = Names::new(
    "Rôles qui voient le bouton",
    "Roles that see the button",
    "Roles que ven el botón",
    "Rollen, die die Schaltfläche sehen",
    "Ruoli che vedono il pulsante",
);
pub const ROLES_HELP: Names = Names::new(
    "Vide : tous ceux qui peuvent modifier la fiche.",
    "Empty: everyone who can change the record.",
    "Vacío: todos los que pueden modificar la ficha.",
    "Leer: alle, die den Eintrag ändern können.",
    "Vuoto: tutti quelli che possono modificare la scheda.",
);
pub const MATCH_FIELD: Names = Names::new(
    "Champ de l'évènement à comparer",
    "Field of the event to compare",
    "Campo del evento que comparar",
    "Zu vergleichendes Feld des Ereignisses",
    "Campo dell'evento da confrontare",
);
pub const MATCH_TO: Names = Names::new(
    "Champ de la fiche qui a la même valeur",
    "Field of the record with the same value",
    "Campo de la ficha con el mismo valor",
    "Feld des Eintrags mit demselben Wert",
    "Campo della scheda con lo stesso valore",
);
pub const MATCH_HELP: Names = Names::new(
    "Pour un évènement de l'entreprise qui ne vient d'aucune fiche. Deux fiches ne doivent pas pouvoir avoir la même valeur.",
    "For an event of the company that comes from no record. No two records can have the same value.",
    "Para un evento de la empresa que no viene de ninguna ficha. Dos fichas no deben poder tener el mismo valor.",
    "Für ein Ereignis des Unternehmens, das von keinem Eintrag kommt. Zwei Einträge dürfen nicht denselben Wert haben können.",
    "Per un evento dell'azienda che non viene da nessuna scheda. Due schede non devono poter avere lo stesso valore.",
);
pub const AWAITS: Names = Names::new(
    "Fiches du workflow à attendre",
    "Records of the workflow to wait for",
    "Fichas del workflow que esperar",
    "Abzuwartende Einträge des Workflows",
    "Schede del workflow da attendere",
);
pub const AWAITS_HELP: Names = Names::new(
    "Leur objet. Celles que ses actions ont créées, et celles ajoutées à la main depuis la fiche suivie.",
    "Their object. Those that its actions made, and those added by hand from the record followed.",
    "Su objeto. Las que crearon sus acciones y las añadidas a mano desde la ficha seguida.",
    "Ihr Objekt. Die, die seine Aktionen erstellt haben, und die von Hand am verfolgten Eintrag hinzugefügten.",
    "Il loro oggetto. Quelle create dalle sue azioni e quelle aggiunte a mano dalla scheda seguita.",
);
pub const AWAITS_FILTER: Names = Names::new(
    "Lesquelles compter",
    "Which ones to count",
    "Cuáles contar",
    "Welche zählen",
    "Quali contare",
);
pub const QUANTITY: Names = Names::new("Combien", "How many", "Cuántas", "Wie viele", "Quante");
pub const ALL: Names = Names::new("Toutes", "All", "Todas", "Alle", "Tutte");
pub const NONE: Names = Names::new("Aucune", "None", "Ninguna", "Keine", "Nessuna");
pub const AT_LEAST_ONES: Names = Names::new(
    "Au moins…",
    "At least…",
    "Al menos…",
    "Mindestens …",
    "Almeno…",
);
pub const LEAST: Names = Names::new(
    "Nombre de fiches",
    "Number of records",
    "Número de fichas",
    "Anzahl der Einträge",
    "Numero di schede",
);
pub const FULFIL: Names = Names::new("Remplissent", "Meet", "Cumplen", "Erfüllen", "Soddisfano");
pub const TOTAL: Names = Names::new(
    "Total du champ",
    "Total of the field",
    "Total del campo",
    "Summe des Felds",
    "Totale del campo",
);
pub const TOTAL_IS: Names = Names::new(
    "Ce total est",
    "This total is",
    "Este total es",
    "Diese Summe ist",
    "Questo totale è",
);
pub const AT_LEAST: Names = Names::new("au moins", "at least", "al menos", "mindestens", "almeno");
pub const ABOVE: Names = Names::new("plus que", "more than", "más de", "mehr als", "più di");
pub const EQUAL: Names = Names::new("égal à", "equal to", "igual a", "gleich", "uguale a");
pub const BELOW: Names = Names::new(
    "moins que",
    "less than",
    "menos de",
    "weniger als",
    "meno di",
);
pub const AT_MOST: Names = Names::new(
    "au plus",
    "at most",
    "como máximo",
    "höchstens",
    "al massimo",
);
pub const TOTAL_VALUE: Names = Names::new(
    "Valeur à comparer",
    "Value to compare",
    "Valor que comparar",
    "Vergleichswert",
    "Valore da confrontare",
);
pub const OTHERWISE: Names = Names::new(
    "Phrase si aucun cas n'est rempli",
    "Sentence if no case is met",
    "Frase si no se cumple ningún caso",
    "Satz, wenn kein Fall erfüllt ist",
    "Frase se nessun caso è soddisfatto",
);
pub const GOES_TO: Names = Names::new("Aller à", "Go to", "Ir a", "Weiter zu", "Vai a");

pub const MOMENT: Names = Names::new("Quand", "When", "Cuándo", "Wann", "Quando");
pub const ENTERING: Names = Names::new(
    "En entrant dans l'étape",
    "On entering the step",
    "Al entrar en la etapa",
    "Beim Eintritt in den Schritt",
    "Entrando nella fase",
);
pub const DURING: Names = Names::new(
    "Pendant l'étape",
    "During the step",
    "Durante la etapa",
    "Während des Schritts",
    "Durante la fase",
);
pub const LEAVING: Names = Names::new(
    "En sortant de l'étape",
    "On leaving the step",
    "Al salir de la etapa",
    "Beim Verlassen des Schritts",
    "Uscendo dalla fase",
);
pub const SERVICE: Names = Names::new(
    "Que faire ?",
    "What to do?",
    "¿Qué hacer?",
    "Was tun?",
    "Che cosa fare?",
);
pub const OBJECT: Names = Names::new("Objet", "Object", "Objeto", "Objekt", "Oggetto");
pub const FIELD_TO_FILL: Names = Names::new(
    "Champ à remplir",
    "Field to fill in",
    "Campo por rellenar",
    "Auszufüllendes Feld",
    "Campo da compilare",
);
pub const FIELD_HELP: Names = Names::new(
    "Seulement pour « Remplir un champ » : name, ou extended.clé pour un champ ajouté.",
    "Only for “Fill in a field”: name, or extended.key for an added field.",
    "Solo para «Rellenar un campo»: name, o extended.clave para un campo añadido.",
    "Nur für „Feld ausfüllen“: name oder extended.schlüssel für ein hinzugefügtes Feld.",
    "Solo per «Compilare un campo»: name, o extended.chiave per un campo aggiunto.",
);
pub const SENDS: Names = Names::new(
    "Évènement à déclencher",
    "Event to send",
    "Evento que desencadenar",
    "Auszulösendes Ereignis",
    "Evento da attivare",
);
pub const AUTOMATION: Names = Names::new(
    "Automatisme à lancer",
    "Automation to start",
    "Automatismo que iniciar",
    "Zu startende Automatisierung",
    "Automatismo da avviare",
);
pub const FIND_FIRST: Names = Names::new(
    "Retrouver avant de créer",
    "Find before creating",
    "Buscar antes de crear",
    "Vor dem Erstellen suchen",
    "Cercare prima di creare",
);
pub const FIND_FIRST_HELP: Names = Names::new(
    "Seulement pour créer une fiche. Si une fiche est la même pour une règle de doublon exacte, elle sert à sa place, et seuls ses champs vides sont remplis.",
    "Only to create a record. If a record is the same one for an exact duplicate rule, it is used instead, and only its empty fields are filled in.",
    "Solo para crear una ficha. Si una ficha es la misma según una regla de duplicados exacta, se usa en su lugar, y solo se rellenan sus campos vacíos.",
    "Nur zum Erstellen eines Eintrags. Ist ein Eintrag nach einer genauen Dublettenregel derselbe, wird er stattdessen verwendet, und nur seine leeren Felder werden ausgefüllt.",
    "Solo per creare una scheda. Se una scheda è la stessa per una regola di duplicati esatta, viene usata al suo posto, e si compilano solo i suoi campi vuoti.",
);
pub const AFTER: Names = Names::new("Après", "After", "Después de", "Nach", "Dopo");
pub const AFTER_HELP: Names = Names::new(
    "Seulement pendant l'étape. Compté depuis l'entrée dans l'étape.",
    "Only during the step. Counted from when the record enters it.",
    "Solo durante la etapa. Se cuenta desde la entrada en ella.",
    "Nur während des Schritts. Gezählt ab dem Eintritt.",
    "Solo durante la fase. Contato dall'ingresso.",
);

pub const ACTION: Names = Names::new("Action", "Action", "Acción", "Aktion", "Azione");
pub const FIELD: Names = Names::new("Champ", "Field", "Campo", "Feld", "Campo");
pub const VALUE: Names = Names::new(
    "Valeur fixe",
    "Fixed value",
    "Valor fijo",
    "Fester Wert",
    "Valore fisso",
);
pub const VALUE_HELP: Names = Names::new(
    "2026-12-31 pour une date, true ou false, la clé d'une valeur d'une liste, plusieurs séparées par des virgules.",
    "2026-12-31 for a date, true or false, the key of a value of a list, several separated by commas.",
    "2026-12-31 para una fecha, true o false, la clave de un valor de una lista, varios separados por comas.",
    "2026-12-31 für ein Datum, true oder false, der Schlüssel eines Listenwerts, mehrere durch Kommas getrennt.",
    "2026-12-31 per una data, true o false, la chiave di un valore di un elenco, più valori separati da virgole.",
);
pub const SOURCE: Names = Names::new(
    "Copiée de",
    "Copied from",
    "Copiado de",
    "Kopiert von",
    "Copiato da",
);
pub const DAYS_AFTER: Names = Names::new("Jours", "Days", "Días", "Tage", "Giorni");
pub const SINCE: Names = Names::new("Après", "After", "Después de", "Nach", "Dopo");
pub const ENTERED: Names = Names::new(
    "L'entrée dans l'étape",
    "Entering the step",
    "La entrada en la etapa",
    "Dem Eintritt in den Schritt",
    "L'ingresso nella fase",
);
pub const LEFT: Names = Names::new(
    "La sortie de l'étape",
    "Leaving the step",
    "La salida de la etapa",
    "Dem Verlassen des Schritts",
    "L'uscita dalla fase",
);
pub const TEXT: Names = Names::new(
    "Texte à composer",
    "Text to compose",
    "Texto que componer",
    "Zusammengesetzter Text",
    "Testo da comporre",
);
/// After it, what can be read there.
pub const HOLES: Names = Names::new(
    "Entre accolades, ce qui se remplit : {record.fields.name}, {record.extended.due|long_date|bientôt} avec sa présentation (uppercase, short_date, long_date, amount) et ce qui s'écrit si c'est vide, {step.name}, {step.entered}, {step.left}. De la personne qui fait le passage, si quelqu'un le fait : {person.fields.name}, {person.fields.email}, {person.fields.team}. De la fiche suivie :",
    "Between braces, what gets filled in: {record.fields.name}, {record.extended.due|long_date|soon} with its look (uppercase, short_date, long_date, amount) and what is written if it is empty, {step.name}, {step.entered}, {step.left}. Of the person who makes the passage, if someone does: {person.fields.name}, {person.fields.email}, {person.fields.team}. Of the record followed:",
    "Entre llaves, lo que se rellena: {record.fields.name}, {record.extended.due|long_date|pronto} con su presentación (uppercase, short_date, long_date, amount) y lo que se escribe si está vacío, {step.name}, {step.entered}, {step.left}. De la persona que hace el paso, si alguien lo hace: {person.fields.name}, {person.fields.email}, {person.fields.team}. De la ficha seguida:",
    "In geschweiften Klammern, was ausgefüllt wird: {record.fields.name}, {record.extended.due|long_date|bald} mit Darstellung (uppercase, short_date, long_date, amount) und dem Text, wenn es leer ist, {step.name}, {step.entered}, {step.left}. Von der Person, die den Schritt ausführt, falls es jemand tut: {person.fields.name}, {person.fields.email}, {person.fields.team}. Vom verfolgten Eintrag:",
    "Tra parentesi graffe, ciò che si compila: {record.fields.name}, {record.extended.due|long_date|presto} con la presentazione (uppercase, short_date, long_date, amount) e ciò che si scrive se è vuoto, {step.name}, {step.entered}, {step.left}. Della persona che fa il passaggio, se qualcuno lo fa: {person.fields.name}, {person.fields.email}, {person.fields.team}. Della scheda seguita:",
);
pub const CASE_IF: Names = Names::new("Si", "If", "Si", "Wenn", "Se");

pub const IN_TEAM: Names = Names::new(
    "Quelqu'un de l'équipe",
    "Someone of the team",
    "Alguien del equipo",
    "Jemand aus dem Team",
    "Qualcuno del team",
);
pub const CHOOSE: Names = Names::new("Choisir", "Choose", "Elegir", "Auswählen", "Scegliere");
pub const IN_TURN: Names = Names::new(
    "Chacun son tour",
    "Each in turn",
    "Por turnos",
    "Reihum",
    "A turno",
);
pub const LEAST_BUSY: Names = Names::new(
    "La personne la moins chargée",
    "Whoever has the least to do",
    "La persona con menos carga",
    "Wer am wenigsten zu tun hat",
    "La persona meno carica",
);
pub const MOST_EACH: Names = Names::new(
    "Au plus, par personne",
    "At most, per person",
    "Como máximo, por persona",
    "Höchstens, pro Person",
    "Al massimo, per persona",
);
pub const NOBODY_FREE: Names = Names::new(
    "Si personne n'est libre",
    "If nobody is free",
    "Si nadie está libre",
    "Wenn niemand frei ist",
    "Se nessuno è libero",
);

// ---- What can be done

pub const ARRANGE: Names = Names::new(
    "Modifier tout le workflow",
    "Change the whole workflow",
    "Modificar todo el workflow",
    "Ganzen Workflow ändern",
    "Modifica tutto il workflow",
);
pub const ADD_START: Names = Names::new(
    "Ajouter un autre départ",
    "Add another start",
    "Añadir otro inicio",
    "Weiteren Start hinzufügen",
    "Aggiungi un altro avvio",
);
pub const REMOVE_START: Names = Names::new(
    "Retirer ce départ",
    "Remove this start",
    "Quitar este inicio",
    "Diesen Start entfernen",
    "Togli questo avvio",
);
pub const ADD_STEP: Names = Names::new(
    "Ajouter une étape",
    "Add a step",
    "Añadir una etapa",
    "Schritt hinzufügen",
    "Aggiungi una fase",
);
pub const DELETE_STEP: Names = Names::new(
    "Supprimer l'étape",
    "Delete the step",
    "Eliminar la etapa",
    "Schritt löschen",
    "Elimina la fase",
);
pub const ADD_EVENT: Names = Names::new(
    "Ajouter ce qui peut arriver",
    "Add what can happen",
    "Añadir lo que puede ocurrir",
    "Hinzufügen, was passieren kann",
    "Aggiungi ciò che può succedere",
);
pub const REMOVE_EVENT: Names = Names::new(
    "Retirer cet évènement",
    "Remove this event",
    "Quitar este evento",
    "Dieses Ereignis entfernen",
    "Togli questo evento",
);
pub const ADD_CASE: Names = Names::new(
    "Ajouter un cas",
    "Add a case",
    "Añadir un caso",
    "Fall hinzufügen",
    "Aggiungi un caso",
);
pub const REMOVE_CASE: Names = Names::new(
    "Retirer ce cas",
    "Remove this case",
    "Quitar este caso",
    "Diesen Fall entfernen",
    "Togli questo caso",
);
pub const ADD_ACTION: Names = Names::new(
    "Ajouter une action",
    "Add an action",
    "Añadir una acción",
    "Aktion hinzufügen",
    "Aggiungi un'azione",
);
pub const REMOVE_ACTION: Names = Names::new(
    "Retirer cette action",
    "Remove this action",
    "Quitar esta acción",
    "Diese Aktion entfernen",
    "Togli questa azione",
);
pub const MOVE: Names = Names::new("Déplacer", "Move", "Mover", "Verschieben", "Sposta");
pub const POSITION: Names = Names::new("Place", "Place", "Lugar", "Platz", "Posto");
pub const POSITION_HELP: Names = Names::new(
    "À partir de 1.",
    "From 1.",
    "A partir de 1.",
    "Ab 1.",
    "A partire da 1.",
);
pub const TRY: Names = Names::new(
    "Essayer un texte sur une fiche",
    "Try a text on a record",
    "Probar un texto con una ficha",
    "Text an einem Eintrag ausprobieren",
    "Provare un testo su una scheda",
);
pub const TRY_TEXT_HELP: Names = Names::new(
    "Vide : celui que l'action a. Rien n'est enregistré.",
    "Empty: the one that the action has. Nothing is saved.",
    "Vacío: el que tiene la acción. No se guarda nada.",
    "Leer: der der Aktion. Nichts wird gespeichert.",
    "Vuoto: quello dell'azione. Non si salva nulla.",
);
pub const EXAMPLE: Names = Names::new(
    "Fiche d'exemple",
    "Example record",
    "Ficha de ejemplo",
    "Beispieleintrag",
    "Scheda di esempio",
);
pub const RESULT: Names = Names::new("Résultat", "Result", "Resultado", "Ergebnis", "Risultato");
pub const REFUSED: Names = Names::new(
    "Serait refusé",
    "Would be refused",
    "Se rechazaría",
    "Würde abgelehnt",
    "Sarebbe rifiutato",
);
/// In the middle of a text, between brackets.
pub const LATER: Names = Names::new(
    "connu seulement quand l'action se fait",
    "only known when the action is done",
    "solo se sabe cuando se hace la acción",
    "erst bekannt, wenn die Aktion ausgeführt wird",
    "noto solo quando l'azione si fa",
);
pub const HIDDEN: Names = Names::new(
    "vous n'avez pas accès à cette fiche",
    "you do not have access to this record",
    "no tiene acceso a esta ficha",
    "Sie haben keinen Zugriff auf diesen Eintrag",
    "non ha accesso a questa scheda",
);
pub const UNSURE: Names = Names::new(
    "Un cas ne peut pas être essayé ici : sa condition porte sur l'évènement ou sur la fiche d'origine. Voici le texte s'il ne s'applique pas.",
    "A case cannot be tried here: its condition is about the event or the record that it comes from. This is the text if it does not apply.",
    "Un caso no se puede probar aquí: su condición trata del evento o de la ficha de origen. Este es el texto si no se aplica.",
    "Ein Fall lässt sich hier nicht ausprobieren: Seine Bedingung betrifft das Ereignis oder den Ursprungseintrag. Dies ist der Text, wenn er nicht zutrifft.",
    "Un caso non si può provare qui: la sua condizione riguarda l'evento o la scheda d'origine. Questo è il testo se non si applica.",
);

// ---- What people should know

/// At the top of everything that saves.
pub const ONE_VERSION: Names = Names::new(
    "Chaque enregistrement crée une version : pour plusieurs changements, envoyez tout en une fois avec « Modifier tout le workflow ».",
    "Each save makes a version: for several changes, send them all at once with “Change the whole workflow”.",
    "Cada vez que se guarda se crea una versión: para varios cambios, envíelo todo de una vez con «Modificar todo el workflow».",
    "Jedes Speichern erzeugt eine Version: Mehrere Änderungen auf einmal mit „Ganzen Workflow ändern“ senden.",
    "Ogni salvataggio crea una versione: per più modifiche, invii tutto insieme con «Modifica tutto il workflow».",
);
pub const IS_VERSION: Names = Names::new(
    "C'est la version {version} du workflow.",
    "This is version {version} of the workflow.",
    "Es la versión {version} del workflow.",
    "Das ist Version {version} des Workflows.",
    "È la versione {version} del workflow.",
);
pub const FINISH_THERE: Names = Names::new(
    "Fiches en cours qui finissent sur une version d'avant : {count}.",
    "Records in progress that finish on an earlier version: {count}.",
    "Fichas en curso que terminan en una versión anterior: {count}.",
    "Laufende Einträge, die auf einer früheren Version enden: {count}.",
    "Schede in corso che finiscono su una versione precedente: {count}.",
);
pub const UNCHANGED: Names = Names::new(
    "Rien n'a changé : pas de nouvelle version.",
    "Nothing changed: no new version.",
    "No ha cambiado nada: no hay versión nueva.",
    "Nichts hat sich geändert: keine neue Version.",
    "Non è cambiato nulla: nessuna nuova versione.",
);
pub const STILL_THERE: Names = Names::new(
    "Toujours là, car vous ne les avez pas données : {names}. Pour en supprimer une, utilisez son action.",
    "Still there, because you left them out: {names}. To delete one, use its own action.",
    "Siguen ahí, porque no las ha dado: {names}. Para eliminar una, use su acción.",
    "Noch da, weil nicht angegeben: {names}. Zum Löschen die jeweilige Aktion verwenden.",
    "Ancora lì, perché non le ha date: {names}. Per eliminarne una, usi la sua azione.",
);
pub const DELETES_IN_PROGRESS: Names = Names::new(
    "Plus aucune fiche ne démarrera ce workflow. Fiches en cours : {count}. Elles le finissent.",
    "No record will start this workflow any more. Records in progress: {count}. They finish it.",
    "Ninguna ficha iniciará ya este workflow. Fichas en curso: {count}. Lo terminan.",
    "Kein Eintrag startet diesen Workflow mehr. Laufende Einträge: {count}. Sie beenden ihn.",
    "Nessuna scheda avvierà più questo workflow. Schede in corso: {count}. Lo finiscono.",
);
pub const DELETES_STEP: Names = Names::new(
    "Ses réglages sont perdus, et tout ce qui y mène depuis ces étapes disparaît : {names}.",
    "Its settings are lost, and everything that leads to it from these steps goes away: {names}.",
    "Se pierden sus ajustes, y desaparece todo lo que lleva a ella desde estas etapas: {names}.",
    "Seine Einstellungen gehen verloren, und alles, was von diesen Schritten zu ihm führt, verschwindet: {names}.",
    "Le sue impostazioni si perdono, e sparisce tutto ciò che vi porta da queste fasi: {names}.",
);

pub const RECORDS_READY: Names = Names::new(
    "Les fiches sont prêtes",
    "The records are ready",
    "Las fichas están listas",
    "Die Einträge sind bereit",
    "Le schede sono pronte",
);
pub const ALWAYS: Names = Names::new(
    "Dans tous les autres cas",
    "In all other cases",
    "En todos los demás casos",
    "In allen anderen Fällen",
    "In tutti gli altri casi",
);
