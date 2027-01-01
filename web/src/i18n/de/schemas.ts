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

  addTo: (name) => `Hinzufügen: ${name}`,
  addRow: "Zeile hinzufügen",
  addValue: "Wert hinzufügen",
  emptyList: "Liste noch leer",

  /** Lists of types, such as those of the addresses. */
  deletedType: "Gelöschter Typ",
};
export default schemas;
