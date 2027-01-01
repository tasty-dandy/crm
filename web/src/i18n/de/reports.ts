import type { Texts } from "../index.ts";
import arrange from "./arrange.ts";
import pages from "./pages.ts";

const reports: Texts["reports"] = {
  title: "Berichte",
  customize: "Anpassen",
  create: "Bericht erstellen",
  createHelp:
    "Ein Bericht zeigt die Einträge, die einen Guard erfüllen, mit den Spalten Ihrer Wahl.",
  none: "Noch kein Bericht",
  noneHelp: "Ein Administrator erstellt sie für das ganze Unternehmen.",
  noneForYou: "Ihnen wird kein Bericht angeboten: Sie betreffen Einträge, auf die Sie keinen Zugriff haben.",
  unknown: "Diesen Bericht gibt es nicht, oder Sie haben keinen Zugriff darauf.",
  guard: (guard) => `Guard: ${guard}`,
  all: "Ohne Guard: alle Einträge",
  allowed: "die Sie sehen dürfen",
  empty: "Kein Eintrag vorhanden",
  emptyHelp: "Kein Eintrag, den Sie sehen dürfen, erfüllt diesen Guard:",
  emptyAll: "Sie dürfen noch keinen dieser Einträge sehen, oder es gibt keine.",
  sortBy: (column) => `Nach „${column}“ sortieren`,
  seenBy: "Alle. Ein Bericht wird nur denen angeboten, die seine Einträge sehen dürfen.",

  arrange: {
    ...pages.arrange,
    asItCame: "Es wurde noch kein Bericht platziert.",
    noLongerAsItCame: "Es wurden Berichte platziert.",
    emptySection: "Fügen Sie mit „+“ einen Bericht hinzu: Jede hier platzierte Tabelle ist einer.",
    noneSet: "Noch keine Tabelle passt hierher. Erstellen Sie eine mit „Neues Widget“.",
    refused: "Sind keine Tabellen",
    refusals: {
      ...arrange.refusals,
      report: "Ein Bericht ist eine Tabelle. Ändern Sie die Form in „Tabelle“.",
    },
  },
};
export default reports;
