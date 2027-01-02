//! What a program reads of the forms with code: what each setting is for, and what the code
//! can use.

use crm_kernel::culture::Names;

pub const PLACES: Names = Names::new("Places", "Places", "Huecos", "Plätze", "Posti");
pub const PLACES_HELP: Names = Names::new(
    "Ce que la forme reçoit : un widget met une information dans chacune. Une place se reconnaît à sa clé ; sans clé connue, elle est ajoutée. Une place absente est gardée : la retirer est une action.",
    "What the form receives: a widget puts some information in each one. A place is known by its key; without a known key, it is added. One that is left out is kept: removing it is an action.",
    "Lo que recibe la forma: un widget pone una información en cada uno. Un hueco se reconoce por su clave; sin clave conocida, se añade. Un hueco ausente se conserva: quitarlo es una acción.",
    "Was die Form erhält: Ein Widget setzt in jeden eine Information. Ein Platz wird an seinem Schlüssel erkannt; ohne bekannten Schlüssel wird er hinzugefügt. Ein fehlender Platz bleibt: Entfernen ist eine Aktion.",
    "Ciò che la forma riceve: un widget mette un'informazione in ciascuno. Un posto si riconosce dalla chiave; senza una chiave nota, viene aggiunto. Un posto assente resta: toglierlo è un'azione.",
);
pub const PLACE: Names = Names::new("Place", "Place", "Hueco", "Platz", "Posto");
pub const PLACE_KEY: Names = Names::new(
    "Nom dans le code",
    "Name in the code",
    "Nombre en el código",
    "Name im Code",
    "Nome nel codice",
);
pub const PLACE_KEY_HELP: Names = Names::new(
    "Le code la lit par ce nom : row.label. Créé à partir du nom en anglais s'il n'est pas donné. Il ne change plus.",
    "The code reads it by this name: row.label. Made from the English name when it is not given. It never changes.",
    "El código lo lee con este nombre: row.label. Se crea a partir del nombre en inglés si no se indica. Ya no cambia.",
    "Der Code liest ihn unter diesem Namen: row.label. Wird aus dem englischen Namen gebildet, wenn er fehlt. Er ändert sich nicht mehr.",
    "Il codice lo legge con questo nome: row.label. Creato dal nome in inglese se non è indicato. Non cambia più.",
);
pub const TYPE: Names = Names::new("Reçoit", "Receives", "Recibe", "Erhält", "Riceve");
pub const TYPES: [(&str, Names); 4] = [
    (
        "text",
        Names::new("Texte", "Text", "Texto", "Text", "Testo"),
    ),
    (
        "number",
        Names::new("Nombre", "Number", "Número", "Zahl", "Numero"),
    ),
    ("date", Names::new("Date", "Date", "Fecha", "Datum", "Data")),
    (
        "boolean",
        Names::new(
            "Oui ou non",
            "Yes or no",
            "Sí o no",
            "Ja oder nein",
            "Sì o no",
        ),
    ),
];
pub const REQUIRED: Names = Names::new(
    "Obligatoire",
    "Required",
    "Obligatorio",
    "Pflicht",
    "Obbligatorio",
);

pub const FILES: Names = Names::new("Fichiers", "Files", "Archivos", "Dateien", "File");
pub const FILE: Names = Names::new("Fichier", "File", "Archivo", "Datei", "File");
pub const FILE_KEY: Names = Names::new(
    "Nom du fichier",
    "Name of the file",
    "Nombre del archivo",
    "Name der Datei",
    "Nome del file",
);
pub const FILE_KEY_HELP: Names = Names::new(
    "En .ts, .js ou .mjs. Sans nom, c'est le fichier principal, qui porte la clé de la forme.",
    "In .ts, .js or .mjs. Without a name, it is the main file, named after the key of the form.",
    "En .ts, .js o .mjs. Sin nombre, es el archivo principal, que lleva la clave de la forma.",
    "Mit .ts, .js oder .mjs. Ohne Namen ist es die Hauptdatei, die den Schlüssel der Form trägt.",
    "In .ts, .js o .mjs. Senza nome, è il file principale, che porta la chiave della forma.",
);
pub const CODE: Names = Names::new("Contenu", "Content", "Contenido", "Inhalt", "Contenuto");
/// The same as in the README, for whoever writes code without seeing it.
pub const FILES_HELP: Names = Names::new(
    "Un fichier absent est gardé : n'envoyez que ceux qui changent. Le retirer est une action. \
     20 fichiers et 1 Mio au plus.\n\
     Le fichier principal donne une fois son dessin à widget, qui le relance quand les données \
     changent. Exemple qui marche, avec les places label et value :\n{example}\n\
     \"crm\" fournit :\n\
     - widget(dessin) : le dessin reçoit { rows, total, theme, language, text, open, create, position, call }.\n\
     - rows[i].label : la valeur de la place label. Un texte, un nombre, true, une date AAAA-MM-JJ, ou null.\n\
     - text(row, \"label\") : la même en texte, écrite pour la lecture.\n\
     - theme : les couleurs du CRM (primary, text, muted, line, soft, focus, success, warning, purple, pink, teal).\n\
     - bar(nom, valeur, couleur?) et line(nom, valeur) : une barre, une ligne. .onClick(…) en fait un bouton.\n\
     - root : l'élément HTML à remplir pour tout autre dessin.\n\
     - open(row), create(), position(), call(\"m_module:service\", { … }) : chacun demande son droit, et donne une promesse, null si c'est refusé.\n\
     Un autre fichier s'importe par son nom : import … from \"./scale\". Une bibliothèque est un seul fichier .js ou .mjs sans autre import.\n\
     Toujours interdit : internet, le reste de la page, la session de la personne. Une boucle s'arrête après 2 secondes.",
    "A file that is left out is kept: only send those that change. Removing one is an action. \
     20 files and 1 MiB at most.\n\
     The main file gives its drawing once to widget, which runs it again when the data change. \
     An example that works, with the places label and value:\n{example}\n\
     \"crm\" supplies:\n\
     - widget(drawing): the drawing receives { rows, total, theme, language, text, open, create, position, call }.\n\
     - rows[i].label: the value of the place label. A text, a number, true, a date YYYY-MM-DD, or null.\n\
     - text(row, \"label\"): the same as a text, written for people.\n\
     - theme: the colours of the CRM (primary, text, muted, line, soft, focus, success, warning, purple, pink, teal).\n\
     - bar(name, value, colour?) and line(name, value): a bar, a line. .onClick(…) makes a button of it.\n\
     - root: the HTML element to fill for any other drawing.\n\
     - open(row), create(), position(), call(\"m_module:service\", { … }): each needs its right, and gives a promise, null if it is refused.\n\
     Another file is imported by its name: import … from \"./scale\". A library is a single .js or .mjs file without any other import.\n\
     Always forbidden: the internet, the rest of the page, the session of the person. A loop stops after 2 seconds.",
    "Un archivo ausente se conserva: envíe solo los que cambian. Quitarlo es una acción. \
     20 archivos y 1 MiB como máximo.\n\
     El archivo principal da una vez su dibujo a widget, que lo repite cuando cambian los datos. \
     Ejemplo que funciona, con los huecos label y value:\n{example}\n\
     \"crm\" proporciona:\n\
     - widget(dibujo): el dibujo recibe { rows, total, theme, language, text, open, create, position, call }.\n\
     - rows[i].label: el valor del hueco label. Un texto, un número, true, una fecha AAAA-MM-DD, o null.\n\
     - text(row, \"label\"): lo mismo en texto, escrito para leerse.\n\
     - theme: los colores del CRM (primary, text, muted, line, soft, focus, success, warning, purple, pink, teal).\n\
     - bar(nombre, valor, color?) y line(nombre, valor): una barra, una línea. .onClick(…) lo convierte en botón.\n\
     - root: el elemento HTML que se rellena para cualquier otro dibujo.\n\
     - open(row), create(), position(), call(\"m_module:service\", { … }): cada uno pide su derecho, y da una promesa, null si se rechaza.\n\
     Otro archivo se importa por su nombre: import … from \"./scale\". Una biblioteca es un solo archivo .js o .mjs sin otro import.\n\
     Siempre prohibido: internet, el resto de la página, la sesión de la persona. Un bucle se detiene tras 2 segundos.",
    "Eine fehlende Datei bleibt: Senden Sie nur die geänderten. Entfernen ist eine Aktion. \
     Höchstens 20 Dateien und 1 MiB.\n\
     Die Hauptdatei gibt widget einmal ihre Zeichnung, die bei geänderten Daten erneut läuft. \
     Ein funktionierendes Beispiel mit den Plätzen label und value:\n{example}\n\
     \"crm\" liefert:\n\
     - widget(Zeichnung): Die Zeichnung erhält { rows, total, theme, language, text, open, create, position, call }.\n\
     - rows[i].label: der Wert des Platzes label. Ein Text, eine Zahl, true, ein Datum JJJJ-MM-TT oder null.\n\
     - text(row, \"label\"): dasselbe als Text, zum Lesen geschrieben.\n\
     - theme: die Farben des CRM (primary, text, muted, line, soft, focus, success, warning, purple, pink, teal).\n\
     - bar(Name, Wert, Farbe?) und line(Name, Wert): ein Balken, eine Zeile. .onClick(…) macht daraus eine Schaltfläche.\n\
     - root: das HTML-Element für jede andere Zeichnung.\n\
     - open(row), create(), position(), call(\"m_module:service\", { … }): Jedes braucht sein Recht und gibt ein Promise, null bei Ablehnung.\n\
     Eine andere Datei wird mit ihrem Namen importiert: import … from \"./scale\". Eine Bibliothek ist eine einzige .js- oder .mjs-Datei ohne weiteren Import.\n\
     Immer verboten: das Internet, der Rest der Seite, die Sitzung der Person. Eine Schleife endet nach 2 Sekunden.",
    "Un file assente resta: inviate solo quelli che cambiano. Toglierlo è un'azione. \
     Al massimo 20 file e 1 MiB.\n\
     Il file principale dà una volta il suo disegno a widget, che lo ripete quando i dati cambiano. \
     Esempio che funziona, con i posti label e value:\n{example}\n\
     \"crm\" fornisce:\n\
     - widget(disegno): il disegno riceve { rows, total, theme, language, text, open, create, position, call }.\n\
     - rows[i].label: il valore del posto label. Un testo, un numero, true, una data AAAA-MM-GG, o null.\n\
     - text(row, \"label\"): lo stesso in testo, scritto per la lettura.\n\
     - theme: i colori del CRM (primary, text, muted, line, soft, focus, success, warning, purple, pink, teal).\n\
     - bar(nome, valore, colore?) e line(nome, valore): una barra, una riga. .onClick(…) ne fa un pulsante.\n\
     - root: l'elemento HTML da riempire per ogni altro disegno.\n\
     - open(row), create(), position(), call(\"m_module:service\", { … }): ognuno chiede il suo diritto, e dà una promessa, null se è rifiutato.\n\
     Un altro file si importa con il suo nome: import … from \"./scale\". Una libreria è un solo file .js o .mjs senza altri import.\n\
     Sempre vietato: internet, il resto della pagina, la sessione della persona. Un ciclo si ferma dopo 2 secondi.",
);

pub const RIGHTS: Names = Names::new(
    "Ce qu'elle a le droit de faire",
    "What it may do",
    "Lo que puede hacer",
    "Was sie tun darf",
    "Cosa può fare",
);
pub const RIGHTS_HELP: Names = Names::new(
    "Un administrateur lit ce qui est coché ici, avec le code, avant la mise en production.",
    "An administrator reads what is ticked here, with the code, before it goes to production.",
    "Un administrador lee lo que se marca aquí, con el código, antes de la puesta en producción.",
    "Ein Administrator liest vor dem Produktivstart, was hier angekreuzt ist, zusammen mit dem Code.",
    "Un amministratore legge ciò che è selezionato qui, con il codice, prima della messa in produzione.",
);
pub const CALLS: Names = Names::new(
    "Appeler le service « {name} »",
    "Call the service “{name}”",
    "Llamar al servicio «{name}»",
    "Den Dienst „{name}“ aufrufen",
    "Chiamare il servizio «{name}»",
);

pub const TRIAL: Names = Names::new("Essai", "Trial", "Prueba", "Probe", "Prova");
pub const TRY: Names = Names::new(
    "Vérifier sans enregistrer",
    "Check without saving",
    "Comprobar sin guardar",
    "Prüfen, ohne zu speichern",
    "Verificare senza salvare",
);
pub const TRY_HELP: Names = Names::new(
    "Tout est contrôlé et rien n'est enregistré. La réponse donne dans tried les données que la forme recevrait, avec une information qui convient dans chaque place.",
    "Everything is checked and nothing is saved. The answer has in tried the data that the form would receive, with some information that suits each place.",
    "Todo se comprueba y nada se guarda. La respuesta da en tried los datos que recibiría la forma, con una información adecuada en cada hueco.",
    "Alles wird geprüft, nichts gespeichert. Die Antwort enthält in tried die Daten, die die Form erhalten würde, mit einer passenden Information in jedem Platz.",
    "Tutto è verificato e niente è salvato. La risposta dà in tried i dati che la forma riceverebbe, con un'informazione adatta in ogni posto.",
);
pub const TRY_OBJECT: Names = Names::new(
    "Fiches pour l'essai",
    "Records for the trial",
    "Fichas para la prueba",
    "Einträge für die Probe",
    "Schede per la prova",
);
pub const NOTHING_FOR: Names = Names::new(
    "Pas de données : rien dans ces fiches ne convient à la place « {name} ». Choisissez-en d'autres avec try_object.",
    "No data: nothing in these records suits the place “{name}”. Choose others with try_object.",
    "Sin datos: nada en estas fichas conviene al hueco «{name}». Elija otras con try_object.",
    "Keine Daten: Nichts in diesen Einträgen passt zum Platz „{name}“. Wählen Sie andere mit try_object.",
    "Nessun dato: niente in queste schede va bene per il posto «{name}». Scelga altre con try_object.",
);
pub const NO_RECORDS: Names = Names::new(
    "Pas de données : aucune fiche que vous pouvez lire.",
    "No data: there are no records that you can read.",
    "Sin datos: no hay fichas que pueda leer.",
    "Keine Daten: Es gibt keine Einträge, die Sie lesen können.",
    "Nessun dato: non ci sono schede che può leggere.",
);

pub const ONLY_READ: Names = Names::new(
    "Ce code a été relu, pas exécuté : une personne doit voir le dessin dans l'aperçu de la forme.",
    "This code was read, not run: a person has to see the drawing in the preview of the form.",
    "Este código se ha leído, no ejecutado: una persona debe ver el dibujo en la vista previa de la forma.",
    "Dieser Code wurde gelesen, nicht ausgeführt: Eine Person muss die Zeichnung in der Vorschau der Form ansehen.",
    "Questo codice è stato letto, non eseguito: una persona deve vedere il disegno nell'anteprima della forma.",
);
pub const TO_ACCEPT: Names = Names::new(
    "Un administrateur devra l'accepter avant la mise en production.",
    "An administrator will have to accept it before it goes to production.",
    "Un administrador deberá aceptarlo antes de la puesta en producción.",
    "Ein Administrator muss ihn vor dem Produktivstart akzeptieren.",
    "Un amministratore dovrà accettarlo prima della messa in produzione.",
);
pub const ASKS_MORE: Names = Names::new(
    "La forme demande un droit de plus : {names}.",
    "The form asks for one more right: {names}.",
    "La forma pide un derecho más: {names}.",
    "Die Form verlangt ein weiteres Recht: {names}.",
    "La forma chiede un diritto in più: {names}.",
);
pub const ASKS_SEVERAL: Names = Names::new(
    "La forme demande des droits de plus : {names}.",
    "The form asks for more rights: {names}.",
    "La forma pide más derechos: {names}.",
    "Die Form verlangt weitere Rechte: {names}.",
    "La forma chiede altri diritti: {names}.",
);
pub const CONCERNED: Names = Names::new(
    "Des widgets sont concernés : {names}. Ce qu'ils montraient dans une place retirée ou changée s'en va. Une nouvelle place obligatoire reste à remplir.",
    "Some widgets are concerned: {names}. What they showed in a place that is removed or changed goes away. A new required place remains to be filled.",
    "Afecta a algunos widgets: {names}. Lo que mostraban en un hueco quitado o cambiado desaparece. Un nuevo hueco obligatorio queda por rellenar.",
    "Widgets sind betroffen: {names}. Was sie in einem entfernten oder geänderten Platz zeigten, verschwindet. Ein neuer Pflichtplatz muss noch gefüllt werden.",
    "Alcuni widget sono interessati: {names}. Ciò che mostravano in un posto tolto o cambiato scompare. Un nuovo posto obbligatorio resta da riempire.",
);

pub const REMOVES_PLACE: Names = Names::new(
    "Retirer une place",
    "Remove a place",
    "Quitar un hueco",
    "Einen Platz entfernen",
    "Togliere un posto",
);
pub const REMOVES_FILE: Names = Names::new(
    "Retirer un fichier",
    "Remove a file",
    "Quitar un archivo",
    "Eine Datei entfernen",
    "Togliere un file",
);
pub const DELETES: Names = Names::new(
    "Supprimer la forme",
    "Delete the form",
    "Eliminar la forma",
    "Form löschen",
    "Eliminare la forma",
);
pub const FOR_GOOD: Names = Names::new(
    "Cette forme et son code sont supprimés. Aucun widget ne l'utilise.",
    "This form and its code are deleted. No widget uses it.",
    "Se eliminan esta forma y su código. Ningún widget la usa.",
    "Diese Form und ihr Code werden gelöscht. Kein Widget verwendet sie.",
    "Questa forma e il suo codice sono eliminati. Nessun widget la usa.",
);
pub const USED_BY: Names = Names::new(
    "Widgets qui l'utilisent",
    "Widgets that use it",
    "Widgets que la usan",
    "Widgets, die sie verwenden",
    "Widget che la usano",
);
pub const NAME: Names = Names::new("Nom", "Name", "Nombre", "Name", "Nome");

/// Two places that most drawings need.
pub const LABEL: Names = Names::new("Étiquette", "Label", "Etiqueta", "Bezeichnung", "Etichetta");
pub const VALUE: Names = Names::new("Valeur", "Value", "Valor", "Wert", "Valore");
/// The same on the screen: `web/src/modules/widgets/forms/draft.ts`.
pub const STARTER: &str = r#"import { bar, widget } from "crm";

widget(({ rows }) => {
  for (const row of rows) {
    bar(row.label, row.value);
  }
});
"#;
