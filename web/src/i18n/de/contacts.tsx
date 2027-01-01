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
  /** Its page, for those who compose it. */
  page: {
    from: "Einem Kontakt",
    seenBy: "Die Rollen, die Kontakte sehen dürfen.",
    createFirst: "Legen Sie einen Kontakt an, um die Seite mit echten Daten zu sehen.",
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
  changeLink: "Verknüpfung bearbeiten",
  editLink: (name) => `Verknüpfung bearbeiten: ${name}`,
  removingLink: "Diese Verknüpfung entfernen?",
  removingLinkHelp: (contact, account) =>
    `${contact} ist dann kein Kontakt von ${account} mehr. Beide Einträge bleiben erhalten.`,
  removeLink: "Verknüpfung entfernen",

  accountAdded: "hat eine Firma hinzugefügt",
  accountRemoved: "hat eine Firma entfernt",
  jobTitleChanged: "hat die Funktion geändert",
  linkChanged: "hat die Verknüpfung mit einer Firma geändert",

  /** Nobody can tell who it was any more. */
  anonymising: {
    title: (name) => `${name} anonymisieren?`,
    gone: "Name, E-Mails, Telefonnummern und alle anderen personenbezogenen Angaben verschwinden aus dem Eintrag, aus dem Verlauf und aus den empfangenen Nachrichten.",
    shared: (count) =>
      count === 1
        ? "1 empfangene Nachricht betrifft auch eine andere Person."
        : `${count} empfangene Nachrichten betreffen auch andere Personen.`,
    /** About the data of the others there. */
    sharedHelp: () => "Auch deren Angaben werden dort geleert.",
    see: "Ansehen",
    final: "Das ist endgültig.",
    finalHelp: "Niemand kann es rückgängig machen.",
    inactive: "Deaktiviert",
    by: (when, person) => (person ? `Am ${when} von ${person} anonymisiert.` : `Am ${when} anonymisiert.`),
    closed: "Dieser Eintrag lässt sich nicht mehr ändern.",
    told: "hat die Person anonymisiert",
  },

  reach: "Kontaktdaten",
  noReach: "Keine E-Mail und keine Telefonnummer",
  emails: {
    label: "E-Mail",
    add: "E-Mail hinzufügen",
    edit: "E-Mail bearbeiten",
    removing: "Diese E-Mail entfernen?",
    added: "hat eine E-Mail hinzugefügt",
    updated: "hat eine E-Mail geändert",
    removed: "hat eine E-Mail entfernt",
  },
  phones: {
    label: "Telefonnummer",
    add: "Telefonnummer hinzufügen",
    edit: "Telefonnummer bearbeiten",
    removing: "Diese Telefonnummer entfernen?",
    added: "hat eine Telefonnummer hinzugefügt",
    updated: "hat eine Telefonnummer geändert",
    removed: "hat eine Telefonnummer entfernt",
  },
};
export default contacts;
