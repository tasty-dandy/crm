import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const contacts: Texts["contacts"] = {
  kind: {
    edit: "Kontakt bearbeiten",
    toEdit: "Um Kontakte zu bearbeiten",
    archived: "Kontakt archiviert.",
    nowArchived: "Der Kontakt ist jetzt archiviert.",
    nowRestored: "Der Kontakt ist wiederhergestellt.",
    unknown: "Kontakt nicht gefunden",
    unknownHelp: "Prüfen Sie die Adresse oder suchen Sie den Kontakt in der Liste.",
  },
  list: {
    search: "Name, E-Mail oder Nummer suchen",
    create: "Neuer Kontakt",
    archived: "Archivierte Kontakte",
    noneArchived: "Kein archivierter Kontakt",
    seeArchived: "Archivierte Kontakte ansehen",
    seeAll: "Zurück zu den Kontakten",
    welcome: "Ihr erster Kontakt wartet auf Sie",
    welcomeHelp: "Fügen Sie zum Start eine Person hinzu. Der Name genügt.",
    noMatch: "Kein passender Kontakt",
    noMatchHelp: "Versuchen Sie einen anderen Namen oder weniger Filter.",
    count: (count) => plural(count, "Kontakt", "Kontakte"),
  },
  contact: "Kontakt",
  noContact: "Kein Kontakt",
  noAccount: "Keine Firma",
  noJobTitle: "Ohne Funktion",
  ofAccount: (account) => <>Kontakte von {account}</>,
  seeAll: "Alle Kontakte ansehen",
  seeThese: (count) => `Die ${count} Kontakte ansehen`,

  create: "Kontakt anlegen",
  toCreate: "Um einen Kontakt anzulegen",
  roleAt: (account) => `Aufgabe bei ${account}.`,
  askedForEach: (tenant) => `Von ${tenant} für jeden Kontakt verlangt.`,

  addContact: "Kontakt hinzufügen",
  addAccount: "Firma hinzufügen",
  account: "Firma",
  notKnownYet: "Ist diese Person noch nicht in Ihren Kontakten?",
  createOne: "Einen Kontakt anlegen",
  searchContact: "Kontakt suchen",
  searchAccount: "Firma suchen",
  noAccountFound: "Keine passende Firma.",
  noContactFound: "Kein passender Kontakt.",
  chooseInList: "Wählen Sie aus der Liste.",
  someoneAt: (contact, account) => `${contact} bei ${account}`,
  editJobTitle: (name) => `Funktion bearbeiten: ${name}`,
  saveJobTitle: "Funktion speichern",
  removingLink: "Diese Verknüpfung entfernen?",
  removingLinkHelp: (contact, account) =>
    `${contact} ist dann kein Kontakt von ${account} mehr. Beide Einträge bleiben erhalten.`,
  removeLink: "Verknüpfung entfernen",

  accountAdded: "hat eine Firma hinzugefügt",
  accountRemoved: "hat eine Firma entfernt",
  jobTitleChanged: "hat die Funktion geändert",
};
export default contacts;
