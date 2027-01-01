/** What other programs send to the company: who they are, their contracts, and what is about people. */
import { number, plural } from "../words.ts";

export default {
  title: "Webhook-Dienste",
  intro: "Ein Webhook-Dienst empfängt die Daten eines anderen Programms und gibt sie an Ihre Module weiter.",
  none: "Kein Dienst",
  add: "Dienst hinzufügen",
  exposes: (count: number) =>
    count === 0 ? "Keine bereitgestellte Methode" : plural(count, "bereitgestellte Methode", "bereitgestellte Methoden"),

  name: "Name des Dienstes",
  example: "Beispiel: Onlineshop",
  from: "Wo der Vertrag liegt",
  address: "Externe Adresse",
  space: "Eingehende Verträge",
  spaceHelp: "Die Verträge, die Sie hier ablegen, können mehreren Diensten dienen.",
  contractAddress: "Adresse des Vertrags",
  read: "Vertrag lesen",
  reading: "Wird gelesen…",
  contract: "Vertrag",
  choose: "Wählen Sie einen Vertrag",
  chooseFirst: "Wählen Sie zuerst einen Vertrag.",
  emptySpace: "Noch kein Vertrag. Legen Sie einen ab.",
  deposit: "Vertrag ablegen",
  depositHelp: "Eine JSON- oder YAML-Datei, sofort gespeichert.",
  nothingSaved: "Es wird nichts gespeichert.",
  usedBy: (services: string) => `Verwendet von ${services}`,
  unused: "Kein Dienst verwendet ihn",
  deleteContract: "Vertrag löschen",

  methods: "Bereitzustellende Methoden",
  expose: (method: string) => `${method} bereitstellen`,
  count: (exposed: number, all: number) => `${number(exposed)} von ${number(all)} bereitgestellt`,
  lost: (names: string) =>
    `In diesem Vertrag fehlt jetzt: ${names}. Diese Auswahl wird beim Speichern entfernt.`,
  reserved:
    "Dieser Vertrag beschreibt Felder, deren Name dem CRM vorbehalten ist. Es fügt sie jeder empfangenen Nachricht selbst hinzu:",

  structure: (method: string) => `Struktur von ${method}`,
  quoted: (text: string) => `„${text}“`,
  noBody: "Der Vertrag beschreibt für diese Methode keine JSON-Daten.",
  onlyOne: (type: string) => `Diese Methode sendet einen einzigen Wert: ${type}.`,
  property: "Eigenschaft",
  model: (name: string) => `Modell ${name}`,
  object: (path: string) => `Objekt ${path}`,
  message: "Nachricht",
  same: (model: string, many: boolean) => `wie ${model}${many ? " (Liste)" : ""}`,
  also: (models: string) => `Auch mit den Eigenschaften von ${models}, an anderer Stelle beschrieben.`,
  choice: "Eine der möglichen Formen",
  required: "erforderlich",
  optional: "optional",
  kinds: {
    text: "Text",
    number: "Zahl",
    integer: "ganze Zahl",
    boolean: "ja oder nein",
    object: "Objekt",
    list: "Liste",
  },
  formats: {
    "date-time": "Datum und Uhrzeit",
    date: "Datum",
    time: "Uhrzeit",
    email: "E-Mail",
    uri: "Webadresse",
    url: "Webadresse",
    uuid: "Kennung",
  },
  wraps: { list: "Liste", map: "nach Name" },
  or: " oder ",
  orEmpty: ", darf leer sein",
  unsaid: "Typ nicht angegeben",

  personal: "DSGVO",
  isPersonal: (what: string) => `DSGVO: ${what}`,
  whole: "Dieses ganze Modell gilt als personenbezogen. Geben Sie besser die betroffenen Eigenschaften an.",
  shared: (model: string, methods: string) =>
    `Das Modell ${model} dient auch ${methods}: Seine Markierungen gelten dort ebenfalls.`,
  clearing: (model: string) => `DSGVO-Markierung entfernen: ${model}?`,
  clears: (count: number) =>
    count === 1 ? "Auch diese Eigenschaft ist dann nicht mehr markiert:" : "Auch diese Eigenschaften sind dann nicht mehr markiert:",
  clear: "Markierungen entfernen",

  askDeletion: "Dienst löschen…",
  delete: "Dienst löschen",
  deletes: "Seine bereitgestellten Methoden und seine DSGVO-Markierungen werden mit ihm gelöscht. Das lässt sich nicht rückgängig machen.",
};
