//! What a program is told of the presets: the words of their page.

use crm_kernel::culture::Names;

pub const ADD: Names = Names::new(
    "Créer le preset",
    "Create the preset",
    "Crear el preset",
    "Preset erstellen",
    "Crea il preset",
);
pub const CHANGE: Names = Names::new(
    "Changer le preset",
    "Change the preset",
    "Cambiar el preset",
    "Preset ändern",
    "Cambia il preset",
);
pub const DELETE: Names = Names::new(
    "Supprimer le preset",
    "Delete the preset",
    "Eliminar el preset",
    "Preset löschen",
    "Elimina il preset",
);
pub const OBJECT: Names = Names::new(
    "S'applique à",
    "Applies to",
    "Se aplica a",
    "Gilt für",
    "Si applica a",
);
pub const OBJECT_HELP: Names = Names::new(
    "Ne change plus une fois le preset créé. Décrivez l'action avec cette valeur pour savoir quels champs remplir.",
    "Does not change once the preset is created. Describe the action with this value to know which fields to fill in.",
    "Ya no cambia una vez creado el preset. Describa la acción con este valor para saber qué campos rellenar.",
    "Ändert sich nicht mehr, sobald das Preset erstellt ist. Beschreiben Sie die Aktion mit diesem Wert, um die ausfüllbaren Felder zu erfahren.",
    "Non cambia più una volta creato il preset. Descriva l'azione con questo valore per sapere quali campi compilare.",
);
pub const VALUES: Names = Names::new(
    "Champs remplis",
    "Fields filled in",
    "Campos rellenados",
    "Vorausgefüllte Felder",
    "Campi precompilati",
);
pub const VALUES_HELP: Names = Names::new(
    "Une ligne par champ rempli : « source », copié de là à l'ouverture du formulaire, ou « value », toujours cette valeur. Un champ absent reste comme il est ; une ligne avec le champ seul le retire.",
    "One line for each field filled in: “source”, copied from there when the form opens, or “value”, always this value. A field that is left out stays as it is; a line with the field alone takes it out.",
    "Una línea por campo rellenado: «source», copiado de ahí al abrir el formulario, o «value», siempre ese valor. Un campo ausente queda como está; una línea con solo el campo lo quita.",
    "Eine Zeile pro ausgefülltem Feld: „source“, beim Öffnen des Formulars von dort kopiert, oder „value“, immer dieser Wert. Ein fehlendes Feld bleibt, wie es ist; eine Zeile nur mit dem Feld entfernt es.",
    "Una riga per campo compilato: «source», copiato da lì all'apertura del modulo, o «value», sempre questo valore. Un campo assente resta com'è; una riga con il solo campo lo toglie.",
);
pub const FIELD: Names = Names::new("Champ", "Field", "Campo", "Feld", "Campo");
pub const SOURCE: Names = Names::new(
    "Copie depuis une source",
    "Copy from a source",
    "Copia desde una fuente",
    "Kopie aus einer Quelle",
    "Copia da una fonte",
);
pub const VALUE: Names = Names::new(
    "Constante",
    "Constant",
    "Constante",
    "Konstante",
    "Costante",
);
pub const VALUE_HELP: Names = Names::new(
    "2026-12-31 pour une date, true ou false, la clé d'une valeur d'une liste, plusieurs séparées par des virgules.",
    "2026-12-31 for a date, true or false, the key of a value of a list, several separated by commas.",
    "2026-12-31 para una fecha, true o false, la clave de un valor de una lista, varios separados por comas.",
    "2026-12-31 für ein Datum, true oder false, der Schlüssel eines Listenwerts, mehrere durch Kommas getrennt.",
    "2026-12-31 per una data, true o false, la chiave di un valore di un elenco, più valori separati da virgole.",
);
pub const PROFILES: Names = Names::new(
    "Proposé par",
    "Offered by",
    "Ofrecido por",
    "Angeboten von",
    "Proposto da",
);
pub const PROFILE: Names = Names::new("Profil", "Profile", "Perfil", "Profil", "Profilo");
pub const BY_DEFAULT: Names = Names::new(
    "Appliqué par défaut",
    "Applied by default",
    "Aplicado por defecto",
    "Standardmäßig angewendet",
    "Applicato per impostazione predefinita",
);

pub const IMPORTS: Names = Names::new(
    "Utilisé par ces imports",
    "Used by these imports",
    "Usado por estas importaciones",
    "Verwendet von diesen Importen",
    "Usato da queste importazioni",
);
pub const IMPORT: Names = Names::new("Import", "Import", "Importación", "Import", "Importazione");

pub const UNUSED: Names = Names::new(
    "Aucun profil ne l'utilise.",
    "No profile uses it.",
    "Ningún perfil lo usa.",
    "Kein Profil verwendet es.",
    "Nessun profilo lo usa.",
);
pub const ONE_IMPORT_WAITS: Names = Names::new(
    "Un import l'utilise et attendra un autre choix : {names}.",
    "One import uses it, and will wait for another choice: {names}.",
    "Una importación lo usa y esperará otra elección: {names}.",
    "Ein Import verwendet es und wartet dann auf eine andere Wahl: {names}.",
    "Un'importazione lo usa e attenderà un'altra scelta: {names}.",
);
pub const SOME_IMPORTS_WAIT: Names = Names::new(
    "{count} imports l'utilisent et attendront un autre choix : {names}.",
    "{count} imports use it, and will wait for another choice: {names}.",
    "{count} importaciones lo usan y esperarán otra elección: {names}.",
    "{count} Importe verwenden es und warten dann auf eine andere Wahl: {names}.",
    "{count} importazioni lo usano e attenderanno un'altra scelta: {names}.",
);
pub const NEXT_IMPORTS: Names = Names::new(
    "Ces imports rempliront leurs prochaines fiches avec les nouvelles valeurs : {names}.",
    "These imports will fill their next records with the new values: {names}.",
    "Estas importaciones rellenarán sus próximas fichas con los nuevos valores: {names}.",
    "Diese Importe füllen ihre nächsten Datensätze mit den neuen Werten: {names}.",
    "Queste importazioni compileranno le prossime schede con i nuovi valori: {names}.",
);
pub const ONE_LESS: Names = Names::new(
    "Un profil l'utilise et ne le proposera plus : {names}.",
    "One profile uses it, and will no longer offer it: {names}.",
    "Un perfil lo usa y dejará de ofrecerlo: {names}.",
    "Ein Profil verwendet es und bietet es dann nicht mehr an: {names}.",
    "Un profilo lo usa e non lo proporrà più: {names}.",
);
pub const SOME_LESS: Names = Names::new(
    "{count} profils l'utilisent et ne le proposeront plus : {names}.",
    "{count} profiles use it, and will no longer offer it: {names}.",
    "{count} perfiles lo usan y dejarán de ofrecerlo: {names}.",
    "{count} Profile verwenden es und bieten es dann nicht mehr an: {names}.",
    "{count} profili lo usano e non lo proporranno più: {names}.",
);
pub const AT_ONCE: Names = Names::new(
    "Le changement vaut tout de suite pour les profils qui l'utilisent : {names}.",
    "The change applies at once to the profiles that use it: {names}.",
    "El cambio se aplica de inmediato a los perfiles que lo usan: {names}.",
    "Die Änderung gilt sofort für die Profile, die es verwenden: {names}.",
    "La modifica vale subito per i profili che lo usano: {names}.",
);
