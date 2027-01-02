//! What a program is told of the guards: the words of their page, and what a line of conditions
//! can have.

use crm_kernel::culture::{Labels, Names};

pub const ADD: Names = Names::new(
    "Créer le guard",
    "Create the guard",
    "Crear el guard",
    "Guard erstellen",
    "Crea il guard",
);
pub const CHANGE: Names = Names::new(
    "Changer le guard",
    "Change the guard",
    "Cambiar el guard",
    "Guard ändern",
    "Cambia il guard",
);
pub const DELETE: Names = Names::new(
    "Supprimer le guard",
    "Delete the guard",
    "Eliminar el guard",
    "Guard löschen",
    "Elimina il guard",
);
pub const TRY: Names = Names::new("Essayer", "Try it", "Probar", "Ausprobieren", "Provare");

pub const OBJECT: Names = Names::new("Porte sur", "About", "Trata de", "Betrifft", "Riguarda");
pub const OBJECT_HELP: Names = Names::new(
    "Ne change plus après la création. Décrivez l'action avec cette valeur pour savoir ce que les conditions peuvent regarder.",
    "Does not change after the creation. Describe the action with this value to know what the conditions can look at.",
    "Ya no cambia después de la creación. Describa la acción con este valor para saber qué pueden mirar las condiciones.",
    "Ändert sich nach dem Erstellen nicht mehr. Beschreiben Sie die Aktion mit diesem Wert, um zu erfahren, was die Bedingungen prüfen können.",
    "Non cambia più dopo la creazione. Descriva l'azione con questo valore per sapere che cosa le condizioni possono guardare.",
);
pub const OTHER: Names = Names::new(
    "Comparer avec une autre fiche",
    "Compare with another record",
    "Comparar con otra ficha",
    "Mit einem anderen Datensatz vergleichen",
    "Confronta con un'altra scheda",
);
pub const OTHER_HELP: Names = Names::new(
    "Pour des conditions comme « même SIREN que l'autre fiche ». Ce guard ne sera proposé que là où cette autre fiche existe. Ne change plus après la création.",
    "For conditions such as “same company number as the other record”. This guard will only be offered where that other record exists. Does not change after the creation.",
    "Para condiciones como «mismo número de registro que la otra ficha». Este guard solo se propondrá donde exista esa otra ficha. Ya no cambia después de la creación.",
    "Für Bedingungen wie „gleiche Registernummer wie der andere Datensatz“. Dieser Guard wird nur dort angeboten, wo es diesen anderen Datensatz gibt. Ändert sich nach dem Erstellen nicht mehr.",
    "Per condizioni come «stesso numero di registro dell'altra scheda». Questo guard sarà proposto solo dove esiste quest'altra scheda. Non cambia più dopo la creazione.",
);
pub const MATCHING: Names = Names::new(
    "Conditions à remplir",
    "Conditions to meet",
    "Condiciones que cumplir",
    "Zu erfüllende Bedingungen",
    "Condizioni da soddisfare",
);
pub const MATCHINGS: [(&str, Names); 2] = [
    (
        "all",
        Names::new(
            "Toutes ces conditions",
            "All these conditions",
            "Todas estas condiciones",
            "Alle diese Bedingungen",
            "Tutte queste condizioni",
        ),
    ),
    (
        "any",
        Names::new(
            "Au moins une de ces conditions",
            "At least one of these conditions",
            "Al menos una de estas condiciones",
            "Mindestens eine dieser Bedingungen",
            "Almeno una di queste condizioni",
        ),
    ),
];

pub const CONDITIONS: Names = Names::new(
    "Conditions",
    "Conditions",
    "Condiciones",
    "Bedingungen",
    "Condizioni",
);
pub const CONDITIONS_HELP: Names = Names::new(
    "Une ligne par condition. Une ligne avec un `key` connu change cette condition, sinon elle est ajoutée. Une condition absente est gardée ; `removed` la retire, avec ce qu'elle contient. Trois niveaux de groupes au plus.",
    "One line for each condition. A line with a known `key` changes this condition, otherwise it is added. One that is left out is kept; `removed` takes it out, with what it contains. Three levels of groups at most.",
    "Una línea por condición. Una línea con una `key` conocida cambia esa condición; si no, se añade. Una condición ausente se conserva; `removed` la quita, con lo que contiene. Tres niveles de grupos como máximo.",
    "Eine Zeile pro Bedingung. Eine Zeile mit bekanntem `key` ändert diese Bedingung, sonst wird sie hinzugefügt. Eine fehlende Bedingung bleibt; `removed` entfernt sie samt Inhalt. Höchstens drei Gruppenebenen.",
    "Una riga per condizione. Una riga con una `key` nota cambia quella condizione, altrimenti viene aggiunta. Una condizione assente resta; `removed` la toglie, con ciò che contiene. Al massimo tre livelli di gruppi.",
);
pub const KEY: Names = Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave");
pub const KEY_HELP: Names = Names::new(
    "Sa place, comme « 2.1 », donnée en ouvrant le guard. Un nouveau groupe en a besoin pour que d'autres lignes se mettent dedans : n'importe quel texte.",
    "Its place, such as “2.1”, given when the guard is opened. A new group needs one for other lines to go inside: any text.",
    "Su lugar, como «2.1», indicado al abrir el guard. Un grupo nuevo la necesita para que otras líneas entren en él: cualquier texto.",
    "Ihr Platz, zum Beispiel „2.1“, wie beim Öffnen des Guards angegeben. Eine neue Gruppe braucht einen, damit andere Zeilen hineinkommen: ein beliebiger Text.",
    "Il suo posto, come «2.1», indicato aprendo il guard. Un nuovo gruppo ne ha bisogno perché altre righe vi entrino: un testo qualsiasi.",
);
pub const WITHIN: Names = Names::new("Dans", "Within", "Dentro de", "In", "Dentro");
pub const WITHIN_HELP: Names = Names::new(
    "`key` du groupe ou de l'objet relié qui la contient. Vide : directement dans le guard.",
    "`key` of the group or of the related object that contains it. Empty: directly in the guard.",
    "`key` del grupo o del objeto relacionado que la contiene. Vacío: directamente en el guard.",
    "`key` der Gruppe oder des verknüpften Objekts, in der sie steht. Leer: direkt im Guard.",
    "`key` del gruppo o dell'oggetto collegato che la contiene. Vuoto: direttamente nel guard.",
);
pub const TYPE: Names = Names::new("Type", "Type", "Tipo", "Typ", "Tipo");
pub const TYPES: [(&str, Names); 3] = [
    (
        "field",
        Names::new(
            "Information",
            "Information",
            "Información",
            "Information",
            "Informazione",
        ),
    ),
    (
        "group",
        Names::new("Groupe", "Group", "Grupo", "Gruppe", "Gruppo"),
    ),
    (
        "related",
        Names::new(
            "Objet relié",
            "Related object",
            "Objeto relacionado",
            "Verknüpftes Objekt",
            "Oggetto collegato",
        ),
    ),
];
pub const TYPE_HELP: Names = Names::new(
    "`field` si elle n'est pas donnée. Ce que contient un objet relié porte sur la même fiche, et n'a ni groupe ni autre objet relié.",
    "`field` when it is not given. What a related object contains is about the same record, with no group nor other related object.",
    "`field` si no se indica. Lo que contiene un objeto relacionado trata de la misma ficha, sin grupo ni otro objeto relacionado.",
    "`field`, wenn nichts angegeben ist. Was ein verknüpftes Objekt enthält, betrifft denselben Datensatz, ohne Gruppe oder weiteres verknüpftes Objekt.",
    "`field` se non è indicato. Ciò che contiene un oggetto collegato riguarda la stessa scheda, senza gruppi né altri oggetti collegati.",
);
pub const INFORMATION: Names = Names::new(
    "Information",
    "Information",
    "Información",
    "Information",
    "Informazione",
);
pub const COMPARISON: Names = Names::new(
    "Comparaison",
    "Comparison",
    "Comparación",
    "Vergleich",
    "Confronto",
);
/// In the order of [`crate::model::Comparison`].
pub const COMPARISONS: [(&str, Names); 12] = [
    ("is", Names::new("est", "is", "es", "ist", "è")),
    (
        "is_not",
        Names::new("n'est pas", "is not", "no es", "ist nicht", "non è"),
    ),
    (
        "contains",
        Names::new("contient", "contains", "contiene", "enthält", "contiene"),
    ),
    (
        "not_contains",
        Names::new(
            "ne contient pas",
            "does not contain",
            "no contiene",
            "enthält nicht",
            "non contiene",
        ),
    ),
    (
        "above",
        Names::new(
            "est supérieur à",
            "is above",
            "es mayor que",
            "ist größer als",
            "è maggiore di",
        ),
    ),
    (
        "below",
        Names::new(
            "est inférieur à",
            "is below",
            "es menor que",
            "ist kleiner als",
            "è minore di",
        ),
    ),
    (
        "between",
        Names::new(
            "est entre",
            "is between",
            "está entre",
            "ist zwischen",
            "è tra",
        ),
    ),
    (
        "one_of",
        Names::new(
            "est parmi",
            "is one of",
            "es uno de",
            "ist eines von",
            "è uno di",
        ),
    ),
    (
        "within",
        Names::new("est dans", "is within", "está en", "ist in", "è in"),
    ),
    (
        "me",
        Names::new(
            "est moi, ou mon équipe",
            "is me, or my team",
            "soy yo, o mi equipo",
            "bin ich, oder mein Team",
            "sono io, o il mio team",
        ),
    ),
    (
        "empty",
        Names::new("est vide", "is empty", "está vacío", "ist leer", "è vuoto"),
    ),
    (
        "filled",
        Names::new(
            "est rempli",
            "is filled in",
            "está relleno",
            "ist ausgefüllt",
            "è compilato",
        ),
    ),
];
pub const VALUE: Names = Names::new("Valeur", "Value", "Valor", "Wert", "Valore");
pub const VALUE_HELP: Names = Names::new(
    "La clé d'une valeur de liste, `true` ou `false`, une date `AAAA-MM-JJ`, un nombre ou un texte. Plusieurs pour `one_of`, et le début puis la fin pour `between` : séparés par des virgules, ou un par ligne.",
    "The key of a value of a list, `true` or `false`, a date `YYYY-MM-DD`, a number or a text. Several for `one_of`, and the start then the end for `between`: separated by commas, or one on each line.",
    "La clave de un valor de lista, `true` o `false`, una fecha `AAAA-MM-DD`, un número o un texto. Varios para `one_of`, y el inicio y el fin para `between`: separados por comas, o uno por línea.",
    "Der Schlüssel eines Listenwerts, `true` oder `false`, ein Datum `JJJJ-MM-TT`, eine Zahl oder ein Text. Mehrere für `one_of`, Anfang und Ende für `between`: durch Kommas getrennt oder einer pro Zeile.",
    "La chiave di un valore di elenco, `true` o `false`, una data `AAAA-MM-GG`, un numero o un testo. Più di uno per `one_of`, e l'inizio e la fine per `between`: separati da virgole, o uno per riga.",
);
pub const OTHER_FIELD: Names = Names::new(
    "Information de l'autre fiche",
    "Information of the other record",
    "Información de la otra ficha",
    "Information des anderen Datensatzes",
    "Informazione dell'altra scheda",
);
pub const OTHER_FIELD_HELP: Names = Names::new(
    "À la place d'une valeur, si le guard se compare avec une autre fiche.",
    "In place of a value, if the guard is compared with another record.",
    "En lugar de un valor, si el guard se compara con otra ficha.",
    "Anstelle eines Werts, wenn der Guard mit einem anderen Datensatz vergleicht.",
    "Al posto di un valore, se il guard si confronta con un'altra scheda.",
);
pub const CASE: Names = Names::new(
    "Respecter les majuscules",
    "Match case",
    "Distinguir mayúsculas",
    "Groß-/Kleinschreibung beachten",
    "Distingui le maiuscole",
);
pub const ACCENTS: Names = Names::new(
    "Respecter les accents",
    "Match accents",
    "Distinguir acentos",
    "Akzente beachten",
    "Distingui gli accenti",
);
pub const RELATION: Names =
    Names::new("Relation", "Relation", "Relación", "Beziehung", "Relazione");
pub const QUANTITY: Names = Names::new("Quantité", "Quantity", "Cantidad", "Menge", "Quantità");
pub const QUANTITIES: [(&str, Names); 3] = [
    (
        "some",
        Names::new(
            "a au moins un",
            "has at least one",
            "tiene al menos un",
            "hat mindestens ein",
            "ha almeno un",
        ),
    ),
    (
        "none",
        Names::new(
            "n'a aucun",
            "has no",
            "no tiene ningún",
            "hat kein",
            "non ha nessun",
        ),
    ),
    (
        "at_least",
        Names::new(
            "en a au moins",
            "has at least",
            "tiene al menos",
            "hat mindestens",
            "ha almeno",
        ),
    ),
];
pub const LEAST: Names = Names::new("Nombre", "Number", "Número", "Anzahl", "Numero");
pub const REMOVED: Names = Names::new("Retirer", "Remove", "Quitar", "Entfernen", "Rimuovi");

/// `{name}`: what has these informations.
pub const INFORMATION_OF: Names = Names::new(
    "Informations de « {name} », par comparaisons permises :",
    "Information of “{name}”, by allowed comparisons:",
    "Información de «{name}», por comparaciones permitidas:",
    "Informationen zu „{name}“, nach erlaubten Vergleichen:",
    "Informazioni di «{name}», per confronti permessi:",
);
/// `{key}`: of the relation.
pub const RELATION_OF: Names = Names::new(
    "Par la relation `{key}`, « {name} » :",
    "Through the relation `{key}`, “{name}”:",
    "Por la relación `{key}`, «{name}»:",
    "Über die Beziehung `{key}`, „{name}“:",
    "Tramite la relazione `{key}`, «{name}»:",
);
pub const OTHER_HAS: Names = Names::new(
    "Informations de l'autre fiche :",
    "Information of the other record:",
    "Información de la otra ficha:",
    "Informationen des anderen Datensatzes:",
    "Informazioni dell'altra scheda:",
);
pub const LIST: Names = Names::new("liste", "list", "lista", "Liste", "elenco");

pub const RECORD: Names = Names::new("Fiche", "Record", "Ficha", "Eintrag", "Scheda");
pub const RECORD_HELP: Names = Names::new(
    "Identifiant d'une fiche, pour savoir quelles conditions elle remplit. Sans elle, toutes les fiches sont comptées.",
    "Id of a record, to know which conditions it meets. Without it, all the records are counted.",
    "Identificador de una ficha, para saber qué condiciones cumple. Sin ella, se cuentan todas las fichas.",
    "Kennung eines Eintrags, um zu erfahren, welche Bedingungen er erfüllt. Ohne sie werden alle Einträge gezählt.",
    "Identificativo di una scheda, per sapere quali condizioni soddisfa. Senza, vengono contate tutte le schede.",
);
pub const MET: Names = Names::new("Rempli", "Met", "Se cumple", "Erfüllt", "Soddisfatto");
pub const NOT_MET: Names = Names::new(
    "Pas rempli",
    "Not met",
    "No se cumple",
    "Nicht erfüllt",
    "Non soddisfatto",
);
pub const FOUND: Names = Names::new(
    "Fiches reliées",
    "Related records",
    "Fichas relacionadas",
    "Verknüpfte Einträge",
    "Schede collegate",
);
pub const MATCHED: Names = Names::new(
    "Qui remplissent les conditions",
    "That meet the conditions",
    "Que cumplen las condiciones",
    "Die die Bedingungen erfüllen",
    "Che soddisfano le condizioni",
);
pub const COUNTED: Names = Names::new(
    "{met} sur {total}. Seules comptent les fiches que la personne a le droit de voir, sans les archivées.",
    "{met} of {total}. Only the records that the person may see count, without the archived ones.",
    "{met} de {total}. Solo cuentan las fichas que la persona puede ver, sin las archivadas.",
    "{met} von {total}. Es zählen nur die Einträge, die die Person sehen darf, ohne die archivierten.",
    "{met} su {total}. Contano solo le schede che la persona può vedere, senza quelle archiviate.",
);

/// `{names}`: of what uses it.
pub const AT_ONCE: Names = Names::new(
    "Le changement vaut tout de suite partout où ce guard est utilisé : {names}.",
    "The change applies at once everywhere this guard is used: {names}.",
    "El cambio se aplica de inmediato en todos los lugares donde se usa este guard: {names}.",
    "Die Änderung gilt sofort überall, wo dieser Guard verwendet wird: {names}.",
    "La modifica vale subito ovunque questo guard sia usato: {names}.",
);
pub const BEFORE_AFTER: Names = Names::new(
    "Fiches qui le remplissaient : {before}. Qui le rempliront : {after}.",
    "Records that met it: {before}. That will meet it: {after}.",
    "Fichas que lo cumplían: {before}. Que lo cumplirán: {after}.",
    "Einträge, die ihn bisher erfüllten: {before}. Künftig: {after}.",
    "Schede che lo soddisfacevano: {before}. Che lo soddisferanno: {after}.",
);
/// `{names}`: of the specializations.
pub const LEAVING: Names = Names::new(
    "Fiches qui n'auront plus « {names} » : {count}. Ce qui est déjà rempli est gardé.",
    "Records that will no longer have “{names}”: {count}. What is already filled in is kept.",
    "Fichas que ya no tendrán «{names}»: {count}. Lo que ya está rellenado se conserva.",
    "Einträge, für die „{names}“ nicht mehr gilt: {count}. Was schon ausgefüllt ist, bleibt erhalten.",
    "Schede che non avranno più «{names}»: {count}. Ciò che è già compilato viene conservato.",
);
/// `{names}`: of the workflows, each with its records.
pub const IN_PROGRESS: Names = Names::new(
    "Les fiches en cours dans ces workflows sont concernées tout de suite, même sur une ancienne version : {names}.",
    "The records in progress in these workflows are concerned at once, even on an old version: {names}.",
    "Las fichas en curso en estos workflows se ven afectadas de inmediato, incluso en una versión antigua: {names}.",
    "Die laufenden Einträge dieser Workflows sind sofort betroffen, auch in einer alten Version: {names}.",
    "Le schede in corso in questi workflow sono interessate subito, anche su una vecchia versione: {names}.",
);
pub const UNUSED: Names = Names::new(
    "Rien ne l'utilise.",
    "Nothing uses it.",
    "Nada lo usa.",
    "Nichts verwendet ihn.",
    "Niente lo usa.",
);
pub const PROBLEM: Names = Names::new("Problème", "Problem", "Problema", "Problem", "Problema");

/// A sentence with what goes in its holes: `{met}`, for instance.
pub fn with(sentence: impl Into<Labels>, holes: &[(&str, String)]) -> Labels {
    let sentence = sentence.into();
    Labels::in_each(|language| {
        let text = sentence.get(language).unwrap_or_default().to_owned();
        holes
            .iter()
            .fold(text, |text, (hole, value)| text.replace(hole, value))
    })
}
