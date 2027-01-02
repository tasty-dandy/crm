/** The fields that lead to a record of another object. */
import type fr from "../fr/links.ts";

const links: typeof fr = {
  /** In the settings. */
  to: "Zielobjekt",
  pick: "Im Diagramm auswählen",
  picking: "Klicken Sie im Diagramm auf das Objekt, zu dem dieses Feld führt.",
  missing: "Fehlt ein Objekt? Sein Modul ist unter „Benötigt“ nicht angekreuzt.",
  /** The guards of a link. */
  constraint: "Bedingung",
  constraintHelp: "Der gewählte Eintrag muss diesen Guard erfüllen. Sonst wird nichts gespeichert.",
  noConstraint: "Keine",
  searchFilter: "Suchfilter",
  searchFilterHelp: "Die Suche schlägt nur Einträge vor, die diesen Guard erfüllen. Nichts wird abgelehnt.",
  noSearchFilter: "Keiner",
  chooseModules: "Benötigte Module auswählen",
  saveAndReturn: "Speichern und zurück zum Feld",
  modulesSaved: "Die benötigten Module sind gespeichert. Machen Sie mit Ihrem Feld weiter.",
  /** Of an object seen from that of another module. */
  elsewhere: "Dieses Objekt gehört zu einem anderen Modul: Es wird auf seiner eigenen Seite geändert.",
  elsewhereShort: "Objekt eines anderen Moduls",
  ofAnother: "aus einem anderen Modul",

  /** In the records. */
  search: (name) => `In „${name}“ suchen`,
  noMatch: "Kein Eintrag passt.",
  /** Until its name is known. */
  reading: "…",
  hidden: "Eintrag, den Sie nicht sehen dürfen",
  archived: (name) => `${name} (archiviert)`,
  archivedNote: "Archiviert",

  /** What comes with a module only leads to what comes with one. */
  delivered: "Nur die mit dem Modul gelieferten Daten können gewählt werden.",
  noneDelivered: "Keine gelieferten Daten passen.",
};
export default links;
