import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const accounts: Texts["accounts"] = {
  statuses: { prospect: "Interessent", customer: "Kunde", inactive: "Inaktiv" },
  kind: {
    edit: "Firma bearbeiten",
    toEdit: "Um Firmen zu bearbeiten",
    archived: "Firma archiviert.",
    nowArchived: "Die Firma ist jetzt archiviert.",
    nowRestored: "Die Firma ist wiederhergestellt.",
    unknown: "Firma nicht gefunden",
    unknownHelp: "Prüfen Sie die Adresse oder suchen Sie die Firma in der Liste.",
  },
  /** Its page, for those who compose it. */
  page: {
    from: "Einer Firma",
    seenBy: "Die Rollen, die Firmen sehen dürfen.",
    createFirst: "Legen Sie eine Firma an, um die Seite mit echten Daten zu sehen.",
  },
  list: {
    search: "Namen suchen",
    create: "Neue Firma",
    archived: "Archivierte Firmen",
    noneArchived: "Keine archivierte Firma",
    seeArchived: "Archivierte Firmen ansehen",
    seeAll: "Zurück zu den Firmen",
    welcome: "Ihr erster Kunde wartet auf Sie",
    welcomeHelp: "Fügen Sie zum Start eine Firma hinzu. Wenige Angaben genügen.",
    noMatch: "Keine passende Firma",
    noMatchHelp: "Versuchen Sie einen anderen Namen oder weniger Filter.",
    count: (count) => plural(count, "Firma", "Firmen"),
  },
  allStatuses: "Alle Status",
  allIndustries: "Alle Branchen",
  noIndustry: "Ohne Branche",

  create: "Firma anlegen",
  toCreate: "Um eine Firma anzulegen",
  askedForEach: (tenant) => `Von ${tenant} für jede Firma verlangt.`,
  restLater: "Der Rest wird später im Eintrag ergänzt.",

  progress: "Fortschritt",
  bravo: "Glückwunsch!",
  nowCustomer: (name) => `${name} ist jetzt Ihr Kunde.`,
  customerAgain: (name) => `${name} ist wieder Ihr Kunde.`,
  seeParent: "Übergeordnete Firma ansehen",
  hiddenParent: "Eine Firma, die Sie nicht sehen",

  removeThisAddress: (line) => `Adresse ${line} entfernen`,
  noAddress: "Keine Adresse",
  usedFor: "Verwendet für",
  addressLine: "Adresse",
  addressMore: "Adresszusatz",
  postalCode: "Postleitzahl",
  city: "Ort",
  country: "Land",
  countryAtFirst: (tenant) => `Zunächst das Land von ${tenant}.`,
  withoutCountry: "Ohne Land wird nichts geprüft.",
  /** Beside an address. */
  isPrimary: "Hauptadresse",
  primaryHelp: "Ihr Ort steht oben im Eintrag.",
  replacesPrimary: (which: string) => `Sie ersetzt „${which}“.`,
  /** After an address, in the history. */
  notPrimary: (which: string) => `${which} ist nicht mehr die Hauptadresse`,
  /** What a service says of an address. */
  checking: {
    check: "Adresse prüfen",
    verified: "Adresse erkannt.",
    unknown: "Adresse nicht erkannt. Prüfen Sie sie oder speichern Sie sie unverändert.",
    noNumber: "Die Straße gibt es, aber nicht diese Nummer. Prüfen Sie sie oder speichern Sie die Adresse unverändert.",
    numberUnknown: "unbekannte Nummer",
    choose: "Wählen Sie die richtige Adresse in der Liste oder speichern Sie Ihre unverändert.",
    saveAnyway: "Sie können die Adresse unverändert speichern.",
    source: (name: string) => `Quelle: ${name}`,
    unverified: "Nicht geprüft",
    checkIt: "Prüfen",
    checkThis: (line: string) => `Adresse ${line} prüfen`,
  },
  saveAddress: "Adresse speichern",
  removingAddress: "Diese Adresse entfernen?",
  addressAdded: "hat eine Adresse hinzugefügt",
  addressUpdated: "hat eine Adresse bearbeitet",
  addressRemoved: "hat eine Adresse entfernt",
  statusChanged: "hat den Status geändert",

  industries: {
    noneYet: "Noch keine Branche. Ein Administrator legt sie unter „Module“ an.",
    deleted: "Gelöschte Branche",
  },
};
export default accounts;
