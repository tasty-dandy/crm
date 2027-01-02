/** What an administrator exposes to the programs that make reports. */
import { number, plural } from "../words.ts";

export default {
  title: "Daten für Berichte",
  subtitle: (tenant: string) =>
    `Was ein Programm wie Excel oder Power BI in ${tenant} lesen kann.`,
  seenByAll: "Wer einen Bericht öffnet, sieht alles, was der Schlüssel gelesen hat, unabhängig von den eigenen Rechten hier.",
  exposed: "Freigegebene Daten",
  count: (count: number, all: number) => `${plural(count, "Objekt", "Objekte")} von ${all}`,
  none: "Noch ist nichts freigegeben.",
  noneHelp:
    "Wählen Sie die Objekte, die Ihre Berichte brauchen. Ein Programm liest sie dann mit einem API-Schlüssel und kann hier nie etwas ändern.",
  base: "Basismodul",
  module: (name: string) => `Modul ${name}`,
  /** Under the name of an object. */
  people: "Die Zuständigen der Datensätze.",
  with: (tables: string) => `Mit: ${tables}.`,
  lists: (lists: string) => `Listen: ${lists}.`,
  columns: (count: number, all: number) => `${plural(count, "Spalte", "Spalten")} von ${all}`,
  choose: "Spalten",
  columnsOf: (object: string) => `Spalten von „${object}“`,
  /** Beside a column. */
  personal: "DSGVO",
  isNew: "Neu",
  always: "immer",
  several: "mehrere Werte",
  fresh: "Neue Spalten warten auf Ihre Entscheidung",
  freshHelp: "Sie enthalten personenbezogene Daten: Sie werden erst ausgegeben, wenn Sie sie auswählen.",
  personalOut: (count: number) =>
    count === 1 ? "1 „DSGVO“-Spalte wird ausgegeben" : `${count} „DSGVO“-Spalten werden ausgegeben`,
  personalComing: (count: number) =>
    count === 1
      ? "1 „DSGVO“-Spalte wird künftig ausgegeben"
      : `${count} „DSGVO“-Spalten werden künftig ausgegeben`,
  kept: "Ihre Entscheidung wird im Verlauf festgehalten.",
  losing: "Diese Daten nicht mehr freigeben?",
  losingHelp:
    "Berichte, die sie verwenden, werden möglicherweise nicht mehr aktualisiert. Was bereits anderswo geladen wurde, bleibt dort.",
  lose: "Nicht mehr freigeben",
  cancelling: "Ihre Änderungen verwerfen?",
  forget: "Änderungen verwerfen",
  /** In the history. */
  noColumn: "keine",
  readers: "Verbindungen, die diese Daten lesen",
  createKey: "API-Schlüssel erstellen",
  /** `right`: its name. */
  readersHelp: (right: string) =>
    `Ein API-Schlüssel liest sie, wenn sein Zugriffsprofil das Recht „${right}“ hat. Er gilt höchstens ein Jahr.`,
  noReader: "Noch liest kein API-Schlüssel diese Daten.",
  address: "Adresse für das Programm",
  howTo: "So verbinden Sie Excel oder Power BI",
  steps: [
    "Erstellen Sie ein Zugriffsprofil mit dem Recht, die Daten für Berichte zu lesen und die gewünschten Objekte zu sehen, und danach einen API-Schlüssel.",
    "In Excel: Daten, Daten abrufen, Aus anderen Quellen, Aus OData-Datenfeed. In Power BI: Daten abrufen, OData-Feed.",
    "Fügen Sie die Adresse von oben ein.",
    "Wählen Sie die Authentifizierung „Standard“. Geben Sie einen beliebigen Benutzernamen ein und den Schlüssel als Passwort.",
    "Wählen Sie die gewünschten Tabellen: Ihre Verknüpfungen sind schon bekannt.",
  ],
  keyOf: (owner: string) => `API-Schlüssel von ${owner}`,
  readAt: (moment: string) => `Zuletzt gelesen: ${moment}`,
  neverRead: "Nie verwendet",
  until: (day: string) => `Bis ${day}`,
  endsIn: (days: number) =>
    days === 0 ? "Endet heute" : `Endet in ${plural(days, "Tag", "Tagen")}`,
  tooLong: "Abgelehnt: Er gilt länger als ein Jahr",
  /** When an access profile gets the right, and where a key is made. */
  longKeys: (count: number, names: string) =>
    count === 1
      ? `Dieser Schlüssel gilt länger als ein Jahr: ${names}. Er behält sein Ende und seine anderen Rechte, kann die Daten für Berichte aber nicht lesen.`
      : `Diese Schlüssel gelten länger als ein Jahr: ${names}. Sie behalten ihr Ende und ihre anderen Rechte, können die Daten für Berichte aber nicht lesen.`,
  aYear: "Dieses Zugriffsprofil liest die Daten für Berichte: Der Schlüssel gilt höchstens ein Jahr.",
  onlyYours: (objects: string) =>
    `Ihre Rolle zeigt Ihnen nicht alle Datensätze (${objects}): Berichte mit diesem Schlüssel enthalten nur die, die Sie sehen.`,
  /** When someone is anonymised. */
  copies: "Anderswo können Kopien bleiben.",
  copiesHelp: (count: number, names: string) =>
    count === 1
      ? `Diese Verbindung liest die Kontakte für Berichte: ${names}. Lassen Sie die Daten dort aktualisieren.`
      : `Diese Verbindungen lesen die Kontakte für Berichte: ${names}. Lassen Sie die Daten dort aktualisieren.`,

  /** The same data, sent each night. */
  snowflake: {
    title: "Übertragung an Snowflake",
    intro: "Das CRM kann dieselben Daten jede Nacht an das Snowflake-Konto Ihres Unternehmens senden. Jede Übertragung ersetzt die vorherige.",
    seenByAll: "Alle Datensätze werden gesendet, unabhängig von den Rechten der einzelnen Personen. Danach entscheidet Snowflake, wer sie liest, und berechnet die Rechenzeit.",
    account: "Snowflake-Konto",
    accountHelp: "Zum Beispiel „meineorg-meinkonto“ oder die Adresse Ihres Kontos.",
    hour: "Jede Nacht um",
    hourHelp: (timezone: string) => `Uhrzeit in ${timezone}.`,
    names: "In Snowflake verwendete Namen",
    username: "Benutzer",
    role: "Rolle",
    warehouse: "Warehouse",
    database: "Datenbank",
    schema: "Schema",
    toDo: "Der Zugang muss noch in Snowflake geöffnet werden",
    toDoHelp: "Ein Snowflake-Administrator führt dieses Skript einmal aus, danach testen Sie die Verbindung. Vorher wird nichts gesendet.",
    script: "In Snowflake auszuführendes Skript",
    scriptHelp: (role: string) =>
      `Das CRM weist sich mit einem Schlüssel aus: Es gibt kein Passwort. Geben Sie die Rolle ${role}_READER allen, die die Daten lesen sollen. Die letzte Zeile gilt für das ganze Konto: Sie verhindert, dass die gesendeten Daten im Abfrageverlauf gelesen werden.`,
    ready: "Die Übertragung ist eingerichtet.",
    waiting: (hour: string) => `Die erste Übertragung startet um ${hour}.`,
    sent: (moment: string, tables: number, rows: number) =>
      `Letzte Übertragung: ${moment}, ${plural(tables, "Tabelle", "Tabellen")}, ${plural(rows, "Zeile", "Zeilen")}.`,
    sending: "Übertragung läuft…",
    failed: (moment: string) => `Die Übertragung vom ${moment} ist fehlgeschlagen.`,
    retry: "Die Daten der letzten erfolgreichen Übertragung bleiben bestehen. Das CRM versucht es jede Stunde erneut.",
    tried: "Die Verbindung funktioniert.",
    stopping: "Übertragung an Snowflake beenden?",
    stoppingHelp: "Das CRM vergisst seinen Schlüssel und sendet nichts mehr. Die Tabellen in Snowflake bleiben bestehen: Löschen Sie sie dort bei Bedarf.",
  },

  /** What an administrator prepares: some records of an object, and some columns. */
  prepared: {
    views: "Vorbereitete Ansichten",
    viewsHelp: "Eine Ansicht ist eine weitere Tabelle für Ihre Berichte: nur bestimmte Datensätze und bestimmte Spalten. Sie wird ausgegeben, auch wenn ihr Objekt oben nicht ausgewählt ist.",
    noView: "Noch keine Ansicht.",
    newView: "Ansicht vorbereiten",
    viewOf: (object: string, columns: number, guard: string | null) =>
      `${object} · ${guard ?? "alle Datensätze"} · ${plural(columns, "Spalte", "Spalten")}`,
    broken: "Zu korrigieren",
    brokenHelp: "Etwas, das diese Ansicht braucht, ist nicht mehr da, oder ihr Guard hängt davon ab, wer schaut. Sie wird eventuell nicht mehr ausgegeben: Korrigieren Sie sie.",
    viewIntro: "Eine vorbereitete Ansicht: eine weitere Tabelle für Ihre Berichte, nur mit diesen Datensätzen und diesen Spalten.",
    gone: "Diese Ansicht gibt es nicht mehr",
    name: "1. Name",
    keyHelp: "Der technische Name ändert sich danach nicht mehr.",
    keyKept: "Der technische Name ändert sich nicht mehr.",
    key: "Technischer Name, auf Englisch",
    keyExample: "active_customers",
    records: "2. Welche Datensätze",
    recordsHelp: "Ein Objekt und ein Guard zum Filtern. Archivierte Datensätze werden nicht ausgegeben.",
    object: "Objekt",
    guard: "Nur behalten (Guard, optional)",
    everything: "Alle Datensätze",
    met: (met: number, total: number) => `${plural(met, "Datensatz", "Datensätze")} von ${number(total)}`,
    seeThem: "Ansehen",
    hiddenObject: "Dieses Objekt ist nicht als Ganzes freigegeben: Nur diese Datensätze und diese Spalten werden ausgegeben.",
    wholeObject: "Dieses Objekt ist auch als Ganzes freigegeben, mit den dafür ausgewählten Spalten.",
    which: "3. Welche Spalten",
    whichHelp: "Die des Objekts und die eines verknüpften Objekts, wenn es nur eines gibt.",
    identifier: "Kennung",
    preview: "4. Vorschau",
    previewHelp: "Die ersten Zeilen, so wie ein Bericht sie lesen wird.",
    noRow: "Kein Datensatz zum Anzeigen.",
    chooseFirst: "Wählen Sie mindestens eine Spalte.",
    empty: "Leer",
    yes: "Ja",
    no: "Nein",
    losingColumns: "Diese Spalten entfernen?",
    losingColumnsHelp: "Berichte, die sie verwenden, werden möglicherweise nicht mehr aktualisiert.",
    withdraw: "Spalten entfernen",
    deleting: (name: string) => `Ansicht „${name}“ löschen?`,
    deletingHelp: "Berichte, die sie verwenden, werden nicht mehr aktualisiert. Es wird kein Datensatz gelöscht.",
    askDeletion: "Ansicht löschen…",
  },
};
