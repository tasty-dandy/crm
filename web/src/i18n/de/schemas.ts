import type { Texts } from "../index.ts";

const schemas: Texts["schemas"] = {
  toEdit: "Um Eigenschaften zu bearbeiten",
  types: {
    text: "Text",
    number: "Zahl",
    date: "Datum",
    boolean: "Ja oder Nein",
    list: "Werteliste",
    link: "Verknüpfung mit einem Objekt",
    file: "Datei",
    object: "Feldgruppe",
  },
  format: "Format",
  formats: {
    single_line: "Eine Zeile",
    multiline: "Mehrere Zeilen",
    mermaid: "Mermaid-Diagramm",
  },
  formatHelp: {
    single_line: "Ein Feld mit einer Zeile.",
    multiline: "Ein großes Feld über die ganze Breite.",
    mermaid: "Der Text des Diagramms wird eingegeben, das Diagramm erscheint darunter über die ganze Breite.",
  },
  diagram: "Diagramm",
  diagramOf: (name: string) => `Diagramm: ${name}`,
  diagramExample: "Beispiel: flowchart LR, dann in einer neuen Zeile A[Angebot] --> B[Auftrag]",
  /** `line`: where to look, if it is known. */
  notDrawn: (line: number | null): string =>
    line === null ? "Dieses Diagramm kann nicht gezeichnet werden." : `Dieses Diagramm kann nicht gezeichnet werden: Prüfen Sie Zeile ${line}.`,
  keptAnyway: "Der Text bleibt unverändert erhalten.",

  groupDeletedToo: "Die Felder dieser Gruppe werden ebenfalls gelöscht.",

  example: "Beispiel: Umsatz",
  typeHelp: "Der Typ kann geändert werden, solange kein Eintrag einen Wert in diesem Feld hat.",
  typeInUse: "Einträge haben bereits einen Wert in diesem Feld: Der Typ kann nicht mehr geändert werden.",
  groupExample:
    "Beispiel: Standorte mit Ort und Fläche. Die Felder wählen Sie direkt im Anschluss.",
  repeatable: "In einem Eintrag wiederholbar",
  several: "Mehrere Werte möglich",
  personal: "Personenbezogene Angabe (DSGVO)",
  personalHelp:
    "Daran lässt sich jemand erkennen. Im Eintrag eines Kontakts wird der Wert geleert, wenn die Person anonymisiert wird.",
  personalGroup: "Ja, wie die Gruppe, die dieses Feld enthält.",
  /** In a diagram. */
  personalShort: "DSGVO",
  searchable: "In der globalen Suche auffindbar",
  searchableHelp: "Was mit Strg+K eingegeben wird, wird auch in diesem Feld gesucht.",

  addTo: (name) => `Hinzufügen: ${name}`,
  addRow: "Zeile hinzufügen",
  addValue: "Wert hinzufügen",
  emptyList: "Liste noch leer",

  /** Lists of types, such as those of the addresses. */
  deletedType: "Gelöschter Typ",

  /** Fields that only tell the end of their values. */
  approvals: {
    title: "Freizugeben",
    waitingFor: (field: string) => `Offene Änderung: ${field}`,
    newValue: (field: string) => `${field}: neuer Wert wartet`,
    /** After the name of a person, before the value. */
    proposes: "schlägt vor:",
    oldStays: "Bis zur Freigabe gilt der alte Wert.",
    together: (fields: string) => `${fields} gehören zusammen: Die Antwort gilt für alle.`,
    alone: "Sie sind die einzige Person im Unternehmen: Sie können Ihre eigene Änderung freigeben.",
    /** Before the names of roles, or what follows. */
    approvedBy: "Freigabe möglich durch",
    administrator: "einen Administrator",
    nobody: "Niemand sonst hat diese Rolle: Ein Administrator kann freigeben oder eine Rolle hinzufügen.",
    emptied: "dieses Feld leeren",
    aloneTitle: "Eigene Änderung freigeben?",
    aloneHelp: "Derzeit kann das niemand sonst tun. Im Verlauf steht, dass Sie sie allein freigegeben haben.",
    refuseTitle: "Diese Änderung ablehnen?",
    reason: "Grund",
    refuseHelp: (author: string) => `Der alte Wert bleibt. ${author} sieht den Grund.`,
    refused: (field: string, by: string | null, at: string | null) =>
      `Änderung abgelehnt: ${field}${by ? `, von ${by}` : ""}${at ? `, ${at}` : ""}.`,
    alreadyAsked: "Ein neuer Wert wartet bereits auf die Freigabe.",
    nothing: "Nichts freizugeben",
    nothingHelp: "Die Änderungen, die Sie freigeben können, erscheinen hier.",
    record: "Datensatz",
    change: "Änderung",
    askedBy: "Angefragt von",
    /** In the history of a record, after the name of a person. */
    history: {
      created: (field: string) => `hat eine freizugebende Änderung angefragt: ${field}`,
      accepted: (field: string) => `hat die Änderung angenommen: ${field}`,
      refused: (field: string) => `hat die Änderung abgelehnt: ${field}`,
      withdrawn: (field: string) => `hat die eigene Änderungsanfrage zurückgezogen: ${field}`,
      cancelled: (field: string) => `hat die Änderungsanfrage aufgehoben: ${field}`,
      alone: "Vom Verfasser freigegeben, dem einzigen Benutzer des Unternehmens.",
    },
  },
  files: {
    none: "Keine",
    count: (count) => `${count} Dateien`,
    notCopied: "Datei nicht kopiert",
    erased: "Gelöscht",
    erasedNamed: (name) => `${name} (gelöscht)`,
    sent: (size, by, day) => `${size} · ${by}, ${day}`,
    open: (name) => `${name} öffnen`,
    download: "Herunterladen",
    downloadThis: (name) => `${name} herunterladen`,
    add: "Datei hinzufügen",
    addImage: "Bild ablegen",
    replace: "Datei ersetzen",
    replaceImage: "Bild ersetzen",
    largest: (size) => `Höchstens ${size} pro Datei.`,
    order: "Das erste ist das Bild des Eintrags. Durch Ziehen werden sie sortiert.",
    earlier: (name) => `${name} nach vorne`,
    later: (name) => `${name} nach hinten`,
    sending: (name) => `${name} wird gesendet`,
    stop: "Anhalten",
    stopThis: (name) => `Senden von ${name} anhalten`,
    close: (name) => `${name} verwerfen`,
    wait: "Eine Datei wird noch gesendet.",
    removed: "Vor weniger als 30 Tagen entfernt",
    putBack: "Wiederherstellen",
    putBackThis: (name) => `${name} wiederherstellen`,
  },

  masked: {
    hide: "Verbergen",
    copy: "Kopieren",
    copied: "Kopiert.",
    /** In the history of a record, after the name of a person. */
    shown: (field: string) => `hat das Feld „${field}“ angezeigt`,
    given: (field: string, service: string) => `hat das Feld „${field}“ an „${service}“ gegeben`,
    another: (field: string) => `Neuer Wert für „${field}“`,
    kept: (now: string) => `Aktuell: ${now}. Bleibt, wenn Sie nichts eingeben.`,
    clear: "Leeren",
    cleared: "Der Wert wird beim Speichern gelöscht.",
    keep: "Aktuellen Wert behalten",
    unmask: "Alle werden diese Werte sehen",
    unmaskHelp: "Die Werte dieses Feldes werden nicht mehr maskiert: Alle, die den Datensatz sehen, sehen sie vollständig, auch im Verlauf.",
    unmaskAnyway: "Nicht mehr maskieren",
  },

  /** The fields that lead to members or to teams. */
  people: {
    member: "Mitglied des Unternehmens",
    team: "Team",
    add: "Person hinzufügen",
    addTeam: "Team hinzufügen",
    search: "Namen suchen",
    noMatch: "Kein Name passt.",
    only: (team) => `Nur die Personen des Teams „${team}“.`,
    notSeen: "Wer hier gewählt wird, erhält dadurch keinen Zugriff auf den Datensatz.",
    /** In the filter of a list. */
    me: "ich",
    myTeam: "mein Team",
  },
};
export default schemas;
