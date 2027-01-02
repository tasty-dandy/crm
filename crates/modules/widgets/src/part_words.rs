//! The texts of what is on a page, as the grids of the screen say them: see
//! `web/src/i18n/fr/arrange.ts` and `pages.ts`.

use crm_kernel::culture::Names;

pub const ADDS_SECTION: Names = Names::new(
    "Ajouter une section",
    "Add a section",
    "Añadir una sección",
    "Abschnitt hinzufügen",
    "Aggiungere una sezione",
);
pub const ARRANGES: Names = Names::new(
    "Composer la page",
    "Arrange the page",
    "Componer la página",
    "Seite gestalten",
    "Comporre la pagina",
);
pub const ADDS_INSIDE: Names = Names::new(
    "Ajouter dedans",
    "Add inside",
    "Añadir dentro",
    "Darin hinzufügen",
    "Aggiungere all'interno",
);
pub const MOVES: Names = Names::new("Déplacer", "Move", "Mover", "Verschieben", "Spostare");
pub const DELETES_SECTION: Names = Names::new(
    "Supprimer la section",
    "Delete the section",
    "Eliminar la sección",
    "Abschnitt löschen",
    "Eliminare la sezione",
);
pub const DELETES_TAB: Names = Names::new(
    "Supprimer l'onglet",
    "Delete the tab",
    "Eliminar la pestaña",
    "Reiter löschen",
    "Eliminare la linguetta",
);
pub const REMOVES: Names = Names::new(
    "Retirer de la page",
    "Take off the page",
    "Quitar de la página",
    "Von der Seite entfernen",
    "Togliere dalla pagina",
);
pub const WHAT: Names = Names::new("Quoi", "What", "Qué", "Was", "Che cosa");
pub const WHAT_HELP: Names = Names::new(
    "Un widget qui existe déjà garde son contenu : le changer depuis le module le change sur toutes les pages où il est. Ce qui ne peut pas aller ici est dans la liste, avec la raison.",
    "A widget that already exists keeps its content: changing it from the module changes it on every page that has it. What cannot go here is in the list, with the reason.",
    "Un widget que ya existe conserva su contenido: cambiarlo desde el módulo lo cambia en todas las páginas donde está. Lo que no puede ir aquí está en la lista, con el motivo.",
    "Ein vorhandenes Widget behält seinen Inhalt: Wird es im Modul geändert, ändert es sich auf allen Seiten, auf denen es steht. Was nicht hierher passt, steht mit dem Grund in der Liste.",
    "Un widget già esistente mantiene il suo contenuto: cambiarlo dal modulo lo cambia su tutte le pagine in cui si trova. Ciò che non può andare qui è nell'elenco, con il motivo.",
);
pub const SECTION: Names = Names::new("Section", "Section", "Sección", "Abschnitt", "Sezione");
pub const TAB: Names = Names::new("Onglet", "Tab", "Pestaña", "Reiter", "Linguetta");
pub const FIRST_TAB: Names =
    Names::new("Onglet 1", "Tab 1", "Pestaña 1", "Reiter 1", "Linguetta 1");
pub const LINK_TO: Names = Names::new(
    "Lien vers une page",
    "Link to a page",
    "Enlace a una página",
    "Link zu einer Seite",
    "Link a una pagina",
);
pub const LIST_OF: Names = Names::new(
    "La liste « {name} »",
    "The list “{name}”",
    "La lista «{name}»",
    "Die Liste „{name}“",
    "L'elenco «{name}»",
);
pub const LIST_DETAIL: Names = Names::new(
    "Recherche, tri, filtres et nouvelle fiche.",
    "Search, sorting, filters and new record.",
    "Búsqueda, orden, filtros y nueva ficha.",
    "Suche, Sortierung, Filter und neuer Eintrag.",
    "Ricerca, ordinamento, filtri e nuova scheda.",
);
pub const NEW_WIDGET: Names = Names::new(
    "Nouveau widget",
    "New widget",
    "Nuevo widget",
    "Neues Widget",
    "Nuovo widget",
);
pub const NEW_WIDGET_HELP: Names = Names::new(
    "Il est créé dans le module, puis placé ici.",
    "It is made in the module, then placed here.",
    "Se crea en el módulo y luego se coloca aquí.",
    "Es wird im Modul erstellt und dann hier platziert.",
    "Viene creato nel modulo, poi collocato qui.",
);
pub const SUPPLIED: Names = Names::new(
    "Fourni par le CRM",
    "Supplied by the CRM",
    "Proporcionado por el CRM",
    "Vom CRM bereitgestellt",
    "Fornito dal CRM",
);
pub const SECTION_HELP: Names = Names::new(
    "Il se voit au-dessus de la section. Sans nom, rien ne se voit.",
    "It is shown above the section. Without a name, nothing is shown.",
    "Se ve encima de la sección. Sin nombre, no se ve nada.",
    "Er steht über dem Bereich. Ohne Namen ist nichts zu sehen.",
    "Si vede sopra la sezione. Senza nome, non si vede nulla.",
);
pub const SUPPLIED_HELP: Names = Names::new(
    "Sans nom, il garde le sien.",
    "Without a name, it keeps its own.",
    "Sin nombre, conserva el suyo.",
    "Ohne Namen behält es seinen eigenen.",
    "Senza nome, mantiene il suo.",
);
pub const LINK_TEXT: Names = Names::new(
    "Texte du lien",
    "Text of the link",
    "Texto del enlace",
    "Text des Links",
    "Testo del link",
);
pub const LINK_TEXT_HELP: Names = Names::new(
    "Vide : le nom de la page.",
    "Empty: the name of the page.",
    "Vacío: el nombre de la página.",
    "Leer: der Name der Seite.",
    "Vuoto: il nome della pagina.",
);
pub const TARGET: Names = Names::new(
    "Page ouverte",
    "Page opened",
    "Página que se abre",
    "Geöffnete Seite",
    "Pagina aperta",
);
pub const ARRANGEMENT_NAMES: Names = Names::new(
    "Rangement",
    "Arrangement",
    "Disposición",
    "Anordnung",
    "Disposizione",
);
pub const WIDTH: Names = Names::new("Largeur", "Width", "Ancho", "Breite", "Larghezza");
pub const SIZE: Names = Names::new("Taille", "Size", "Tamaño", "Größe", "Dimensione");
pub const SIZE_HELP: Names = Names::new(
    "Seulement dans une section rangée depuis la gauche.",
    "Only in a section arranged from the left.",
    "Solo en una sección dispuesta desde la izquierda.",
    "Nur in einem Abschnitt, der von links angeordnet ist.",
    "Solo in una sezione disposta da sinistra.",
);
pub const PATH: Names = Names::new("Chemin", "Path", "Camino", "Weg", "Percorso");
pub const IF_RECORD: Names = Names::new(
    "Si la fiche",
    "If the record",
    "Si la ficha",
    "Wenn der Eintrag",
    "Se la scheda",
);
pub const HIDE_EMPTY: Names = Names::new(
    "Le cacher s'il est vide",
    "Hide it when it is empty",
    "Ocultarlo si está vacío",
    "Ausblenden, wenn es leer ist",
    "Nasconderlo se è vuoto",
);
pub const WHEN_SHOWN: Names = Names::new(
    "Quand le montrer",
    "When to show it",
    "Cuándo mostrarlo",
    "Wann es gezeigt wird",
    "Quando mostrarlo",
);
pub const OPENS_TAB: Names = Names::new(
    "Ouvre l'onglet",
    "Opens the tab",
    "Abre la pestaña",
    "Öffnet den Reiter",
    "Apre la linguetta",
);
pub const PLACE: Names = Names::new("Place", "Place", "Lugar", "Platz", "Posto");
pub const WITHIN: Names = Names::new("Dans", "In", "En", "In", "In");
pub const WITHIN_HELP: Names = Names::new(
    "La clé de la section ou de l'onglet. Vide : directement sur la page.",
    "The key of the section or of the tab. Empty: directly on the page.",
    "La clave de la sección o de la pestaña. Vacío: directamente en la página.",
    "Der Schlüssel des Abschnitts oder des Reiters. Leer: direkt auf der Seite.",
    "La chiave della sezione o della linguetta. Vuoto: direttamente sulla pagina.",
);
pub const RANK: Names = Names::new("Rang", "Rank", "Orden", "Rang", "Posizione");
pub const RANK_HELP: Names = Names::new(
    "1 pour le premier. Vide : à la fin.",
    "1 for the first one. Empty: at the end.",
    "1 para el primero. Vacío: al final.",
    "1 für den ersten. Leer: am Ende.",
    "1 per il primo. Vuoto: alla fine.",
);
pub const SHOWS: Names = Names::new("Montrer", "Show", "Mostrar", "Zeigen", "Mostrare");
pub const ALL: Names = Names::new("Tous", "All", "Todos", "Alle", "Tutti");
pub const CHOSEN: Names = Names::new(
    "Un choix",
    "A selection",
    "Una selección",
    "Eine Auswahl",
    "Una selezione",
);
pub const FIELDS: Names = Names::new(
    "Champs, dans cet ordre",
    "Fields, in this order",
    "Campos, en este orden",
    "Felder, in dieser Reihenfolge",
    "Campi, in questo ordine",
);
pub const FIELDS_HELP: Names = Names::new(
    "« Tous » montre aussi les champs ajoutés plus tard. Ce choix ne vaut que pour cette page.",
    "“All” also shows fields added later. This choice is only for this page.",
    "«Todos» muestra también los campos añadidos más tarde. Esta elección solo vale para esta página.",
    "„Alle“ zeigt auch später hinzugefügte Felder. Diese Auswahl gilt nur für diese Seite.",
    "«Tutti» mostra anche i campi aggiunti in seguito. Questa scelta vale solo per questa pagina.",
);
pub const COLUMNS: Names = Names::new(
    "Colonnes, après « Nom »",
    "Columns, after “Name”",
    "Columnas, después de «Nombre»",
    "Spalten, nach „Name“",
    "Colonne, dopo «Nome»",
);
pub const CREATED: Names = Names::new(
    "Créée le",
    "Created on",
    "Creada el",
    "Angelegt am",
    "Creata il",
);
pub const UPDATED: Names = Names::new(
    "Modifiée le",
    "Changed on",
    "Modificada el",
    "Geändert am",
    "Modificata il",
);
pub const WIDGET: Names = Names::new("Widget", "Widget", "Widget", "Widget", "Widget");
pub const WIDGET_HELP: Names = Names::new(
    "Ces réglages ne changent que cette page. Ce que montre le widget se règle avec l'action « Modifier » du widget lui-même, et change alors sur toutes les pages où il est.",
    "These settings only change this page. What the widget shows is set with the action “Change” of the widget itself, and then changes on every page that has it.",
    "Estos ajustes solo cambian esta página. Lo que muestra el widget se ajusta con la acción «Modificar» del propio widget, y entonces cambia en todas las páginas donde está.",
    "Diese Einstellungen ändern nur diese Seite. Was das Widget zeigt, wird mit der Aktion „Ändern“ des Widgets selbst eingestellt und ändert sich dann auf allen Seiten, auf denen es steht.",
    "Queste impostazioni cambiano solo questa pagina. Ciò che mostra il widget si imposta con l'azione «Modifica» del widget stesso, e cambia allora su tutte le pagine in cui si trova.",
);
pub const CONTENT: Names = Names::new("Contenu", "Content", "Contenido", "Inhalt", "Contenuto");
pub const CONTENT_HELP: Names = Names::new(
    "De haut en bas. Chaque élément se reconnaît à sa clé ; sans clé connue, il est ajouté, et « what » dit quoi. Un élément absent est gardé à sa place : le retirer est une action de cet élément. Un nouveau widget se crée avec l'action « Ajouter dedans » d'une section.",
    "From top to bottom. Each element is known by its key; without a known key, it is added, and “what” tells what it is. One that is left out is kept in its place: taking it off is an action of this element. A new widget is made with the action “Add inside” of a section.",
    "De arriba abajo. Cada elemento se reconoce por su clave; sin clave conocida, se añade, y «what» dice qué es. Un elemento ausente se conserva en su lugar: quitarlo es una acción de ese elemento. Un widget nuevo se crea con la acción «Añadir dentro» de una sección.",
    "Von oben nach unten. Jedes Element wird an seinem Schlüssel erkannt; ohne bekannten Schlüssel wird es hinzugefügt, und „what“ sagt, was es ist. Ein fehlendes Element bleibt an seinem Platz: Entfernen ist eine Aktion dieses Elements. Ein neues Widget wird mit der Aktion „Darin hinzufügen“ eines Abschnitts erstellt.",
    "Dall'alto in basso. Ogni elemento si riconosce dalla chiave; senza una chiave nota, viene aggiunto, e «what» dice che cos'è. Un elemento assente resta al suo posto: toglierlo è un'azione di quell'elemento. Un nuovo widget si crea con l'azione «Aggiungere all'interno» di una sezione.",
);
pub const KEY: Names = Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave");
pub const KEY_HELP: Names = Names::new(
    "Elle sert à placer d'autres éléments dedans. Sans elle, le CRM en choisit une.",
    "It is used to place other elements inside. Without it, the CRM chooses one.",
    "Sirve para colocar otros elementos dentro. Sin ella, el CRM elige una.",
    "Er dient dazu, andere Elemente darin zu platzieren. Fehlt er, wählt das CRM einen.",
    "Serve a collocare altri elementi all'interno. Senza, il CRM ne sceglie una.",
);
pub const LEAVES_TABS: Names = Names::new(
    "Le contenu des onglets se suivra, dans leur ordre. Seuls leurs noms disparaissent.",
    "The content of the tabs will follow on, in their order. Only their names go away.",
    "El contenido de las pestañas irá seguido, en su orden. Solo desaparecen sus nombres.",
    "Die Inhalte der Reiter folgen aufeinander, in ihrer Reihenfolge. Nur ihre Namen verschwinden.",
    "Il contenuto delle linguette si seguirà, nel loro ordine. Spariscono solo i loro nomi.",
);
pub const LEAVES_ONE: Names = Names::new(
    "{names} quitte cette page. Il reste dans le menu « + ».",
    "{names} leaves this page. It stays in the “+” menu.",
    "{names} sale de esta página. Queda en el menú «+».",
    "{names} verschwindet von dieser Seite. Es bleibt im Menü „+“.",
    "{names} lascia questa pagina. Resta nel menu «+».",
);
pub const LEAVE_SEVERAL: Names = Names::new(
    "{names} quittent cette page. Ils restent dans le menu « + ».",
    "{names} leave this page. They stay in the “+” menu.",
    "{names} salen de esta página. Quedan en el menú «+».",
    "{names} verschwinden von dieser Seite. Sie bleiben im Menü „+“.",
    "{names} lasciano questa pagina. Restano nel menu «+».",
);
pub const EMPTY_SECTION: Names = Names::new(
    "Section vide : elle ne se voit pas sur la page.",
    "Empty section: it is not shown on the page.",
    "Sección vacía: no se ve en la página.",
    "Leerer Abschnitt: Er ist auf der Seite nicht zu sehen.",
    "Sezione vuota: non si vede sulla pagina.",
);
pub const EMPTY_TAB: Names = Names::new(
    "Onglet vide : il ne se voit pas sur la page.",
    "Empty tab: it is not shown on the page.",
    "Pestaña vacía: no se ve en la página.",
    "Leerer Reiter: Er ist auf der Seite nicht zu sehen.",
    "Linguetta vuota: non si vede sulla pagina.",
);
pub const EMPTY_ONES: Names = Names::new(
    "Vides, donc pas visibles sur la page : {names}.",
    "Empty, so not shown on the page: {names}.",
    "Vacíos, así que no se ven en la página: {names}.",
    "Leer und daher auf der Seite nicht zu sehen: {names}.",
    "Vuoti, quindi non visibili sulla pagina: {names}.",
);
pub const KEPT_ONES: Names = Names::new(
    "Absents de ce que vous avez envoyé, et gardés à leur place : {names}.",
    "Left out of what you sent, and kept in their place: {names}.",
    "Ausentes de lo que ha enviado, y conservados en su lugar: {names}.",
    "Fehlten in dem, was Sie gesendet haben, und bleiben an ihrem Platz: {names}.",
    "Assenti da ciò che ha inviato, e mantenuti al loro posto: {names}.",
);
pub const HIDDEN: Names = Names::new(
    "Vous n'avez pas accès à ses fiches.",
    "You do not have access to its records.",
    "Usted no tiene acceso a sus fichas.",
    "Sie haben keinen Zugriff auf seine Einträge.",
    "Lei non ha accesso alle sue schede.",
);
pub const OBJECT_AWAY: Names = Names::new(
    "Il montre des fiches du module « {module} ». Pour l'ajouter, cochez ce module dans « A besoin de », dans « {home} ».",
    "It shows records of the module “{module}”. To add it, tick this module in “Needs”, in “{home}”.",
    "Muestra fichas del módulo «{module}». Para añadirlo, marque este módulo en «Necesita», en «{home}».",
    "Es zeigt Einträge des Moduls „{module}“. Um es hinzuzufügen, kreuzen Sie dieses Modul unter „Benötigt“ in „{home}“ an.",
    "Mostra schede del modulo «{module}». Per aggiungerlo, selezioni questo modulo in «Ha bisogno di», in «{home}».",
);
pub const FORM_AWAY: Names = Names::new(
    "Sa forme vient du module « {module} ». Pour l'ajouter, cochez ce module dans « A besoin de », dans « {home} ».",
    "Its form comes from the module “{module}”. To add it, tick this module in “Needs”, in “{home}”.",
    "Su forma viene del módulo «{module}». Para añadirlo, marque este módulo en «Necesita», en «{home}».",
    "Seine Form kommt aus dem Modul „{module}“. Um es hinzuzufügen, kreuzen Sie dieses Modul unter „Benötigt“ in „{home}“ an.",
    "La sua forma viene dal modulo «{module}». Per aggiungerlo, selezioni questo modulo in «Ha bisogno di», in «{home}».",
);
pub const APART: Names = Names::new(
    "Aucun chemin assez court ne mène de cette fiche à : {object}.",
    "No path that is short enough leads from this record to: {object}.",
    "Ningún camino lo bastante corto lleva de esta ficha a: {object}.",
    "Kein ausreichend kurzer Weg führt von diesem Eintrag zu: {object}.",
    "Nessun percorso abbastanza breve porta da questa scheda a: {object}.",
);
pub const SINGLE: Names = Names::new(
    "Il montre une seule fiche, et d'ici on en atteint plusieurs. Changez sa forme, en « Liste » par exemple.",
    "It shows a single record, and several are reached from here. Change its form, to “List” for example.",
    "Muestra una sola ficha, y desde aquí se llega a varias. Cambie su forma, por ejemplo a «Lista».",
    "Es zeigt einen einzigen Eintrag, und von hier aus sind mehrere erreichbar. Ändern Sie seine Form, zum Beispiel in „Liste“.",
    "Mostra una sola scheda, e da qui se ne raggiungono diverse. Cambi la sua forma, per esempio in «Lista».",
);
pub const SINGLE_ON_PAGE: Names = Names::new(
    "Il montre une seule fiche, et cette page les montre toutes. Changez sa forme, en « Liste » par exemple, ou placez-le sur la fiche elle-même.",
    "It shows a single record, and this page shows all of them. Change its form, to “List” for example, or place it on the page of the record.",
    "Muestra una sola ficha, y esta página las muestra todas. Cambie su forma, por ejemplo a «Lista», o colóquelo en la propia ficha.",
    "Es zeigt einen einzigen Eintrag, und diese Seite zeigt alle. Ändern Sie seine Form, zum Beispiel in „Liste“, oder platzieren Sie es auf der Seite des Eintrags.",
    "Mostra una sola scheda, e questa pagina le mostra tutte. Cambi la sua forma, per esempio in «Lista», o lo collochi sulla scheda stessa.",
);
pub const ARRANGEMENTS: [(&str, Names); 3] = [
    (
        "left",
        Names::new(
            "Depuis la gauche",
            "From the left",
            "Desde la izquierda",
            "Von links",
            "Da sinistra",
        ),
    ),
    (
        "top",
        Names::new(
            "Depuis le haut",
            "From the top",
            "Desde arriba",
            "Von oben",
            "Dall'alto",
        ),
    ),
    (
        "tabs",
        Names::new(
            "En onglets",
            "In tabs",
            "En pestañas",
            "In Reitern",
            "In linguette",
        ),
    ),
];
pub const WIDTHS: [(&str, Names); 4] = [
    (
        "full",
        Names::new(
            "Toute la largeur",
            "Full width",
            "Todo el ancho",
            "Ganze Breite",
            "Tutta la larghezza",
        ),
    ),
    (
        "two_thirds",
        Names::new(
            "Deux tiers",
            "Two thirds",
            "Dos tercios",
            "Zwei Drittel",
            "Due terzi",
        ),
    ),
    (
        "half",
        Names::new("Moitié", "Half", "Mitad", "Hälfte", "Metà"),
    ),
    (
        "third",
        Names::new(
            "Un tiers",
            "One third",
            "Un tercio",
            "Ein Drittel",
            "Un terzo",
        ),
    ),
];
pub const SIZES: [(&str, Names); 3] = [
    (
        "small",
        Names::new("Petit", "Small", "Pequeño", "Klein", "Piccolo"),
    ),
    (
        "medium",
        Names::new("Moyen", "Medium", "Mediano", "Mittel", "Medio"),
    ),
    (
        "large",
        Names::new("Grand", "Large", "Grande", "Groß", "Grande"),
    ),
];
pub const PATH_HELP: Names = Names::new(
    "Vide : le plus direct. Les autres sont dans l'action « Modifier » de l'élément, une fois placé.",
    "Empty: the most direct one. The others are in the action “Change” of the element, once placed.",
    "Vacío: el más directo. Los demás están en la acción «Modificar» del elemento, una vez colocado.",
    "Leer: der direkteste. Die anderen stehen in der Aktion „Ändern“ des Elements, sobald es platziert ist.",
    "Vuoto: il più diretto. Gli altri sono nell'azione «Modifica» dell'elemento, una volta collocato.",
);
pub const STEP_HELP: Names = Names::new(
    "La clé d'un onglet de cette page, pour l'étape d'un widget.",
    "The key of a tab of this page, for the step of a widget.",
    "La clave de una pestaña de esta página, para el paso de un widget.",
    "Der Schlüssel eines Reiters dieser Seite, für den Schritt eines Widgets.",
    "La chiave di una linguetta di questa pagina, per il passaggio di un widget.",
);
pub const PAGE: Names = Names::new("Page", "Page", "Página", "Seite", "Pagina");
pub const FIELDS_NAMES: Names = Names::new("Champs", "Fields", "Campos", "Felder", "Campi");
pub const AWAITED: Names = Names::new(
    "Seulement si l'étape attend son évènement",
    "Only if the step waits for its event",
    "Solo si la etapa espera su evento",
    "Nur wenn der Schritt auf ihr Ereignis wartet",
    "Solo se la fase attende il suo evento",
);
pub const AWAITED_HELP: Names = Names::new(
    "Si aucun workflow n'écoute cet évènement, le bouton se voit toujours.",
    "If no workflow listens to this event, the button is always shown.",
    "Si ningún workflow escucha este evento, el botón se ve siempre.",
    "Wenn kein Workflow auf dieses Ereignis hört, ist die Schaltfläche immer zu sehen.",
    "Se nessun workflow ascolta questo evento, il pulsante si vede sempre.",
);
pub const SEEN_BY: Names = Names::new(
    "Qui le voit",
    "Who sees it",
    "Quién lo ve",
    "Wer es sieht",
    "Chi lo vede",
);
pub const SEEN_BY_HELP: Names = Names::new(
    "Sans rôle coché, tout le monde. Un administrateur le voit toujours. Cacher un widget ne protège pas ses données : elles restent accessibles ailleurs à qui a le droit de les lire.",
    "With no role ticked, everyone. An administrator always sees it. Hiding a widget does not protect its data: whoever has the right to read it still can elsewhere.",
    "Sin ningún rol marcado, todo el mundo. Un administrador siempre lo ve. Ocultar un widget no protege sus datos: quien tiene derecho a leerlos puede hacerlo en otro lugar.",
    "Ohne angekreuzte Rolle alle. Ein Administrator sieht es immer. Ein Widget auszublenden schützt seine Daten nicht: Wer sie lesen darf, kann das anderswo weiterhin tun.",
    "Senza ruoli selezionati, tutti. Un amministratore lo vede sempre. Nascondere un widget non protegge i suoi dati: chi ha il diritto di leggerli può farlo altrove.",
);
pub const ADD_IF: Names = Names::new(
    "Bouton d'ajout actif si la fiche…",
    "Add button active if the record…",
    "Botón de añadir activo si la ficha…",
    "Schaltfläche zum Hinzufügen aktiv, wenn der Eintrag…",
    "Pulsante di aggiunta attivo se la scheda…",
);
pub const ADD_OTHERWISE: Names = Names::new(
    "Sinon, il affiche",
    "Otherwise, it says",
    "Si no, muestra",
    "Andernfalls zeigt sie",
    "Altrimenti, mostra",
);
