//! What the actions of the programs on contracts and services say.

use crm_kernel::culture::Names;

pub const ADD_CONTRACT: Names = Names::new(
    "Ajouter un contrat externe",
    "Add an external contract",
    "Añadir un contrato externo",
    "Externen Vertrag hinzufügen",
    "Aggiungere un contratto esterno",
);

pub const ADD_SERVICE: Names = Names::new(
    "Ajouter un service",
    "Add a service",
    "Añadir un servicio",
    "Dienst hinzufügen",
    "Aggiungere un servizio",
);

pub const FIND_METHODS: Names = Names::new(
    "Chercher une méthode",
    "Find a method",
    "Buscar un método",
    "Methode suchen",
    "Cercare un metodo",
);

pub const READ_METHOD: Names = Names::new(
    "Voir une méthode",
    "See a method",
    "Ver un método",
    "Methode ansehen",
    "Vedere un metodo",
);

pub const REMOVE_INPUT: Names = Names::new(
    "Retirer une information demandée",
    "Remove something asked for",
    "Quitar un dato solicitado",
    "Abgefragte Angabe entfernen",
    "Togliere un'informazione richiesta",
);

pub const NAME: Names = Names::new("Nom", "Name", "Nombre", "Name", "Nome");

pub const CATEGORY: Names = Names::new(
    "Catégorie",
    "Category",
    "Categoría",
    "Kategorie",
    "Categoria",
);

pub const ADDRESS: Names = Names::new(
    "Adresse du contrat",
    "Address of the contract",
    "Dirección del contrato",
    "Adresse des Vertrags",
    "Indirizzo del contratto",
);

pub const ADDRESS_HELP: Names = Names::new(
    "Où le fichier OpenAPI est publié. Sinon, donnez son contenu dans « file ».",
    "Where the OpenAPI file is published. Otherwise, give its content in “file”.",
    "Dónde está publicado el archivo OpenAPI. Si no, indique su contenido en «file».",
    "Wo die OpenAPI-Datei veröffentlicht ist. Andernfalls geben Sie ihren Inhalt in „file“ an.",
    "Dove è pubblicato il file OpenAPI. Altrimenti, ne dia il contenuto in «file».",
);

pub const FILE: Names = Names::new(
    "Contenu du fichier OpenAPI",
    "Content of the OpenAPI file",
    "Contenido del archivo OpenAPI",
    "Inhalt der OpenAPI-Datei",
    "Contenuto del file OpenAPI",
);

pub const SITE: Names = Names::new(
    "Site appelé",
    "Site called",
    "Sitio llamado",
    "Aufgerufene Website",
    "Sito chiamato",
);

pub const SITE_HELP: Names = Names::new(
    "Un des sites que nomme le contrat. Inutile s'il n'en nomme qu'un.",
    "One of the sites that the contract names. Not needed if it only names one.",
    "Uno de los sitios que nombra el contrato. No hace falta si solo nombra uno.",
    "Eine der Websites, die der Vertrag nennt. Nicht nötig, wenn er nur eine nennt.",
    "Uno dei siti che il contratto nomina. Non serve se ne nomina uno solo.",
);

pub const AGAIN: Names = Names::new(
    "Relire le contrat à son adresse",
    "Read the contract again at its address",
    "Volver a leer el contrato en su dirección",
    "Vertrag an seiner Adresse erneut lesen",
    "Rileggere il contratto al suo indirizzo",
);

pub const AGAIN_HELP: Names = Names::new(
    "Pour passer à sa version actuelle. Un contrat donné par son fichier se remplace avec « file ».",
    "To move to its current version. A contract given as a file is replaced with “file”.",
    "Para pasar a su versión actual. Un contrato dado como archivo se sustituye con «file».",
    "Um zur aktuellen Version zu wechseln. Ein als Datei gegebener Vertrag wird mit „file“ ersetzt.",
    "Per passare alla versione attuale. Un contratto dato come file si sostituisce con «file».",
);

pub const SEARCH: Names = Names::new(
    "Mots cherchés",
    "Words to find",
    "Palabras buscadas",
    "Gesuchte Wörter",
    "Parole cercate",
);

pub const SEARCH_HELP: Names = Names::new(
    "Dans l'adresse et la description des méthodes. Vide : toutes.",
    "In the address and the description of the methods. Empty: all of them.",
    "En la dirección y la descripción de los métodos. Vacío: todos.",
    "In der Adresse und der Beschreibung der Methoden. Leer: alle.",
    "Nell'indirizzo e nella descrizione dei metodi. Vuoto: tutti.",
);

pub const METHOD: Names = Names::new("Méthode", "Method", "Método", "Methode", "Metodo");

pub const METHOD_HELP: Names = Names::new(
    "Comme la donne le contrat : « POST /messages ».",
    "As the contract gives it: “POST /messages”.",
    "Como la da el contrato: «POST /messages».",
    "Wie der Vertrag sie angibt: „POST /messages“.",
    "Come la dà il contratto: «POST /messages».",
);

pub const METHODS: Names = Names::new("Méthodes", "Methods", "Métodos", "Methoden", "Metodi");

pub const SUMMARY: Names = Names::new(
    "Ce qu'elle fait",
    "What it does",
    "Qué hace",
    "Was sie tut",
    "Che cosa fa",
);

pub const DEPRECATED: Names = Names::new(
    "Abandonnée",
    "Deprecated",
    "Obsoleta",
    "Veraltet",
    "Abbandonato",
);

pub const EXPECTS: Names = Names::new(
    "Ce qu'elle attend et répond",
    "What it expects and answers",
    "Lo que espera y responde",
    "Was sie erwartet und antwortet",
    "Che cosa si aspetta e risponde",
);

pub const MODELS: Names = Names::new(
    "Modèles cités",
    "Models named",
    "Modelos citados",
    "Genannte Modelle",
    "Modelli citati",
);

pub const CONTRACT_NAMES: Names = Names::new(
    "Contrat externe",
    "External contract",
    "Contrato externo",
    "Externer Vertrag",
    "Contratto esterno",
);

pub const EFFECT: Names = Names::new(
    "Ce qu'il fait",
    "What it does",
    "Lo que hace",
    "Was er tut",
    "Che cosa fa",
);

pub const READS: Names = Names::new(
    "Lit seulement",
    "Only reads",
    "Solo lee",
    "Liest nur",
    "Legge soltanto",
);

pub const CHANGES: Names = Names::new(
    "Envoie ou modifie",
    "Sends or changes",
    "Envía o modifica",
    "Sendet oder ändert",
    "Invia o modifica",
);

pub const OBJECT: Names = Names::new(
    "Fiche sur laquelle il travaille",
    "Record that it works on",
    "Ficha con la que trabaja",
    "Eintrag, mit dem er arbeitet",
    "Scheda su cui lavora",
);

pub const INPUTS: Names = Names::new(
    "Informations demandées",
    "What it asks for",
    "Datos solicitados",
    "Abgefragte Angaben",
    "Informazioni richieste",
);

pub const INPUTS_HELP: Names = Names::new(
    "Ce que donne celui qui utilise le service. Chaque script les lit par leur clé : « $.text ». Une information que vous ne citez pas reste comme elle est.",
    "What whoever uses the service gives. Each script reads them by their key: “$.text”. One that you do not mention stays as it is.",
    "Lo que da quien usa el servicio. Cada script los lee por su clave: «$.text». Un dato que no mencione queda como está.",
    "Was der Nutzer des Dienstes angibt. Jedes Skript liest sie über ihren Schlüssel: „$.text“. Was Sie nicht nennen, bleibt unverändert.",
    "Ciò che dà chi usa il servizio. Ogni script le legge con la loro chiave: «$.text». Un'informazione che non cita resta com'è.",
);

pub const INPUT: Names = Names::new(
    "Information",
    "Information",
    "Dato",
    "Angabe",
    "Informazione",
);

pub const KEY_NAMES: Names = Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave");

pub const KEY_HELP: Names = Names::new(
    "Celle d'une information déjà là, pour la changer. Une nouvelle la reçoit de son nom en anglais.",
    "That of something already there, to change it. A new one gets it from its name in English.",
    "La de un dato ya existente, para cambiarlo. Uno nuevo la recibe de su nombre en inglés.",
    "Der einer vorhandenen Angabe, um sie zu ändern. Eine neue erhält ihn aus ihrem englischen Namen.",
    "Quella di un'informazione già presente, per cambiarla. Una nuova la riceve dal suo nome in inglese.",
);

pub const TYPE: Names = Names::new("Type", "Type", "Tipo", "Typ", "Tipo");

pub const REQUIRED: Names = Names::new(
    "Obligatoire",
    "Required",
    "Obligatorio",
    "Pflichtangabe",
    "Obbligatorio",
);

pub const NORM: Names = Names::new("Norme", "Norm", "Norma", "Norm", "Norma");

pub const NORM_HELP: Names = Names::new(
    "Clé d'une norme, pour un texte.",
    "Key of a norm, for a text.",
    "Clave de una norma, para un texto.",
    "Schlüssel einer Norm, für einen Text.",
    "Chiave di una norma, per un testo.",
);

pub const TEXT: Names = Names::new("Texte", "Text", "Texto", "Text", "Testo");

pub const NUMBER: Names = Names::new("Nombre", "Number", "Número", "Zahl", "Numero");

pub const BOOLEAN: Names = Names::new(
    "Oui ou non",
    "Yes or no",
    "Sí o no",
    "Ja oder nein",
    "Sì o no",
);

pub const DATE: Names = Names::new("Date", "Date", "Fecha", "Datum", "Data");

pub const PARAMETERS: Names = Names::new(
    "Script JSLT de l'adresse et des en-têtes",
    "JSLT script of the address and the headers",
    "Script JSLT de la dirección y las cabeceras",
    "JSLT-Skript für Adresse und Kopfzeilen",
    "Script JSLT dell'indirizzo e delle intestazioni",
);

pub const PARAMETERS_HELP: Names = Names::new(
    "Donne un objet avec les paramètres de la méthode, par nom. Il lit la fiche et les informations demandées : { \"id\": $.id }.",
    "Gives an object with the parameters of the method, by name. It reads the record and what is asked for: { \"id\": $.id }.",
    "Da un objeto con los parámetros del método, por nombre. Lee la ficha y los datos solicitados: { \"id\": $.id }.",
    "Liefert ein Objekt mit den Parametern der Methode, nach Namen. Es liest den Eintrag und die abgefragten Angaben: { \"id\": $.id }.",
    "Dà un oggetto con i parametri del metodo, per nome. Legge la scheda e le informazioni richieste: { \"id\": $.id }.",
);

pub const BODY: Names = Names::new(
    "Script JSLT de ce qui est envoyé",
    "JSLT script of what is sent",
    "Script JSLT de lo que se envía",
    "JSLT-Skript für das Gesendete",
    "Script JSLT di ciò che viene inviato",
);

pub const BODY_HELP: Names = Names::new(
    "Donne le JSON que la méthode attend : { \"to\": $.phone }.",
    "Gives the JSON that the method expects: { \"to\": $.phone }.",
    "Da el JSON que espera el método: { \"to\": $.phone }.",
    "Liefert das JSON, das die Methode erwartet: { \"to\": $.phone }.",
    "Dà il JSON che il metodo si aspetta: { \"to\": $.phone }.",
);

pub const KEEP: Names = Names::new(
    "Script JSLT de ce qui est gardé",
    "JSLT script of what is kept",
    "Script JSLT de lo que se conserva",
    "JSLT-Skript für das Behaltene",
    "Script JSLT di ciò che viene conservato",
);

pub const KEEP_HELP: Names = Names::new(
    "Lit la réponse du site, et donne un objet, ou une liste pour plusieurs résultats : { \"id\": .id }.",
    "Reads the answer of the site, and gives an object, or a list for several results: { \"id\": .id }.",
    "Lee la respuesta del sitio y da un objeto, o una lista para varios resultados: { \"id\": .id }.",
    "Liest die Antwort der Website und liefert ein Objekt oder eine Liste für mehrere Ergebnisse: { \"id\": .id }.",
    "Legge la risposta del sito e dà un oggetto, o un elenco per più risultati: { \"id\": .id }.",
);

pub const RECORD_NAMES: Names = Names::new("Fiche", "Record", "Ficha", "Eintrag", "Scheda");

pub const RECORD_HELP: Names = Names::new(
    "Clé de la fiche avec laquelle essayer.",
    "Key of the record to try it with.",
    "Clave de la ficha con la que probar.",
    "Schlüssel des Eintrags, mit dem ausprobiert wird.",
    "Chiave della scheda con cui provare.",
);

pub const SENT: Names = Names::new(
    "Ce qui part, ou partirait",
    "What leaves, or would",
    "Lo que sale, o saldría",
    "Was gesendet wird oder würde",
    "Ciò che parte, o partirebbe",
);

pub const ANSWER: Names = Names::new("Réponse", "Answer", "Respuesta", "Antwort", "Risposta");

pub const KEPT: Names = Names::new(
    "Ce qui en est gardé",
    "What is kept of it",
    "Lo que se conserva",
    "Was davon behalten wird",
    "Che cosa se ne conserva",
);

pub const PROBLEM: Names = Names::new("Problème", "Problem", "Problema", "Problem", "Problema");

pub const USED_BY: Names = Names::new(
    "Utilisé par",
    "Used by",
    "Usado por",
    "Verwendet von",
    "Usato da",
);

pub const PROGRAM: Names = Names::new(
    "Agent qui l'a ajouté",
    "Agent that added it",
    "Agente que lo añadió",
    "Agent, der ihn hinzugefügt hat",
    "Agente che lo ha aggiunto",
);

pub const TO_APPROVE: Names = Names::new(
    "Sites à valider par une personne",
    "Sites that a person has to approve",
    "Sitios que una persona debe validar",
    "Von einer Person freizugebende Websites",
    "Siti che una persona deve convalidare",
);

pub const READ_AT: Names = Names::new("Lu le", "Read on", "Leído el", "Gelesen am", "Letto il");

pub const FOR_GOOD: Names = Names::new(
    "Supprimé définitivement.",
    "Deleted for good.",
    "Eliminado definitivamente.",
    "Endgültig gelöscht.",
    "Eliminato definitivamente.",
);

pub const CONCERNED: Names = Names::new(
    "Ce changement touche aussi ce qui l'utilise : {names}.",
    "This also changes what uses it: {names}.",
    "Este cambio afecta también a lo que lo usa: {names}.",
    "Diese Änderung betrifft auch, was ihn verwendet: {names}.",
    "Questa modifica tocca anche ciò che lo usa: {names}.",
);

pub const LOST: Names = Names::new(
    "Ces services perdent la méthode qu'ils appellent : {names}. Changez-les.",
    "These services lose the method that they call: {names}. Change them.",
    "Estos servicios pierden el método que llaman: {names}. Modifíquelos.",
    "Diese Dienste verlieren die Methode, die sie aufrufen: {names}. Ändern Sie sie.",
    "Questi servizi perdono il metodo che chiamano: {names}. Li modifichi.",
);

pub const FIRST_APPROVED: Names = Names::new(
    "Avant le premier appel, une personne doit valider {site}, dans « Modules », {module}, « Contrats externes », {name}.",
    "Before the first call, a person has to approve {site}, in “Modules”, {module}, “External contracts”, {name}.",
    "Antes de la primera llamada, una persona debe validar {site}, en «Módulos», {module}, «Contratos externos», {name}.",
    "Vor dem ersten Aufruf muss eine Person {site} freigeben, unter „Module“, {module}, „Externe Verträge“, {name}.",
    "Prima della prima chiamata, una persona deve convalidare {site}, in «Moduli», {module}, «Contratti esterni», {name}.",
);

pub const NOT_APPROVED: Names = Names::new(
    "Rien n'est parti. Une personne doit valider {site}, dans « Modules », {module}, « Contrats externes », {name}.",
    "Nothing left. A person has to approve {site}, in “Modules”, {module}, “External contracts”, {name}.",
    "No ha salido nada. Una persona debe validar {site}, en «Módulos», {module}, «Contratos externos», {name}.",
    "Es wurde nichts gesendet. Eine Person muss {site} freigeben, unter „Module“, {module}, „Externe Verträge“, {name}.",
    "Non è partito nulla. Una persona deve convalidare {site}, in «Moduli», {module}, «Contratti esterni», {name}.",
);

pub const NO_KEY: Names = Names::new(
    "Rien n'est parti. Une personne doit saisir la clé d'accès, dans « Modules », {module}, « Services », {name}.",
    "Nothing left. A person has to enter the access key, in “Modules”, {module}, “Services”, {name}.",
    "No ha salido nada. Una persona debe introducir la clave de acceso, en «Módulos», {module}, «Servicios», {name}.",
    "Es wurde nichts gesendet. Eine Person muss den Zugangsschlüssel eingeben, unter „Module“, {module}, „Dienste“, {name}.",
    "Non è partito nulla. Una persona deve inserire la chiave di accesso, in «Moduli», {module}, «Servizi», {name}.",
);

pub const STAYS: Names = Names::new(
    "Rien n'est parti : ce service envoie ou modifie quelque chose. La réponse est l'exemple du contrat.",
    "Nothing left: this service sends or changes something. The answer is the example of the contract.",
    "No ha salido nada: este servicio envía o modifica algo. La respuesta es el ejemplo del contrato.",
    "Es wurde nichts gesendet: Dieser Dienst sendet oder ändert etwas. Die Antwort ist das Beispiel des Vertrags.",
    "Non è partito nulla: questo servizio invia o modifica qualcosa. La risposta è l'esempio del contratto.",
);
