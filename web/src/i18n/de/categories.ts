import type { Texts } from "../index.ts";

/** What the external contracts are for, common to the company. */
const texts: Texts["categories"] = {
  title: "Dienstkategorien",
  one: "Kategorie",
  intro: "Eine Kategorie sagt, wozu ein externer Vertrag dient, zum Beispiel „SMS-Dienst“. Alle Module des Unternehmens teilen dieselbe Liste.",
  none: "Keine Kategorie",
  create: "Neue Dienstkategorie",
  submit: "Kategorie erstellen",
  renaming: (name: string) => `„${name}“ umbenennen`,
  keyHelp: "Aus dem englischen Namen gebildet. Er ändert sich nie.",
  choose: "Kategorie (optional)",
  without: "Ohne Kategorie",
  missing: "Nicht in der Liste?",
  actions: "Aktionen",
  noContract: "Keiner",
  delete: "Kategorie löschen",
  unused: "Kein Vertrag gehört dazu.",
};

export default texts;
