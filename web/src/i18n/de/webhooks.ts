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

  here: "Adresse dieser Umgebung",
  inProduction: "Sie sind in der Produktion. Eine Testumgebung hat ihre eigene Adresse und ihr eigenes Geheimnis.",
  inCopy: "Sie sind in einer Testumgebung. Die Produktion hat ihre eigene Adresse und ihr eigenes Geheimnis.",
  receivingAddress: "Empfangsadresse",
  secrets: { hmac: "Geheimnis", api_key: "API-Schlüssel" },
  savedOn: {
    hmac: (day: string) => `Gespeichert: ${day}`,
    api_key: (day: string) => `Gespeichert: ${day}`,
  },
  noSecret: { hmac: "Kein Geheimnis gespeichert", api_key: "Kein Schlüssel gespeichert" },
  replace: "Ersetzen",
  refusedWithoutSecret: "Alle Nachrichten werden abgelehnt, solange hier nichts gespeichert ist.",
  secretForOther:
    "Der Identitätsnachweis hat sich geändert: Das Gespeicherte gilt nicht mehr. Bis dahin werden alle Nachrichten abgelehnt.",
  giving: { hmac: "Geheimnis hinterlegen", api_key: "API-Schlüssel hinterlegen" },
  replacing: { hmac: "Geheimnis ersetzen", api_key: "API-Schlüssel ersetzen" },
  replaces: "Der bisherige Wert gilt ab sofort nicht mehr. Der Absender bleibt derselbe.",
  secretHelp: "Derselbe Wert wie beim Absender. Er wird nie wieder angezeigt.",
  refusedToday: (count: number, time: string) =>
    `Heute ${plural(count, "Nachricht abgelehnt", "Nachrichten abgelehnt")}, die letzte um ${time}`,
  refusedLately: (count: number, when: string) =>
    `${plural(count, "Nachricht abgelehnt", "Nachrichten abgelehnt")} in den letzten 30 Tagen. Die letzte: ${when}`,
  refusedBecause: (told: string, why: string | null) =>
    why ? `${told}. Grund der letzten Ablehnung: ${why}` : `${told}.`,
  refusals: {
    proof: "Signatur oder Schlüssel falsch oder nicht vorhanden. Prüfen Sie diese Einstellungen.",
    time: "Zeitstempel fehlt oder weicht mehr als 5 Minuten von der Uhrzeit des CRM ab.",
    no_secret: "Es war nichts gespeichert, um den Absender zu prüfen.",
    unreadable: "Die Nachricht ist kein lesbares JSON-Objekt.",
    too_large: "Die Nachricht ist größer als 1 MB.",
    not_exposed: "Die Methode ist nicht bereitgestellt.",
    too_many: "Zu viele Nachrichten in derselben Minute.",
  },

  reception: "Empfang",
  sender: "Absender",
  senderOfName: "Steht in jeder empfangenen Nachricht. Ohne Angabe wird er aus dem Namen des Dienstes gebildet.",
  senderHelp: "Steht in jeder empfangenen Nachricht. Bereits empfangene behalten den bisherigen.",
  contractKey: "Kennung des Vertrags",
  contractKeyHelp: "Steht in jeder empfangenen Nachricht. Sie ändert sich nie.",
  methodIn: "Methode gelesen in",
  methodSources: { field: "Einem Feld der Nachricht", header: "Einem Header" },
  methodField: "Name des Feldes",
  methodHeader: "Name des Headers",
  identity: "Identitätsnachweis",
  proofs: { hmac: "HMAC-Signatur", api_key: "API-Schlüssel" },
  hmacHelp: "Jede Nachricht wird mit einem Geheimnis signiert, das nie übertragen wird.",
  apiKeyHelp: "Weniger sicher als eine Signatur: Der Schlüssel wird mit jeder Nachricht übertragen.",
  algorithm: "Algorithmus",
  weak: (name: string) => `${name} (schwach)`,
  weakHelp: "SHA-1 ist ein schwacher Algorithmus. Behalten Sie ihn nur, wenn der Absender keinen anderen anbietet.",
  encoding: "Schreibweise der Signatur",
  encodings: { hex: "Hexadezimal" },
  signatureHeader: "Header der Signatur",
  prefix: "Präfix",
  signed: "Was signiert wird",
  signedParts: { body: "Nur der Inhalt", timestamp_body: "Zeitstempel und Inhalt" },
  timestampHeader: "Header des Zeitstempels",
  separator: "Trennzeichen",
  margin: "Eine Nachricht, deren Signatur mehr als 5 Minuten von der Uhrzeit des CRM abweicht, wird abgelehnt.",
  headerNotSigned:
    "Die Signatur schützt die Header nicht: Wer eine Nachricht abfängt, könnte ihre Methode ändern.",
  keyHeader: "Header des Schlüssels",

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

  /** What a message is about. */
  identifier: {
    title: (method: string) => `Kennung von ${method}`,
    help: "Sie gibt an, worum es in einer Nachricht geht, zum Beispiel um welche Bestellung. Zwei Nachrichten zur selben Bestellung haben dieselbe Kennung.",
    way: "Woher die Kennung kommt",
    ways: { none: "Keine Kennung", fields: "Ein oder mehrere Felder", expression: "Ein JSLT-Ausdruck" },
    field: "Feld",
    addField: "Weiteres Feld hinzufügen",
    choose: "Wählen Sie ein Feld",
    joined: "Die Felder werden in dieser Reihenfolge verbunden, getrennt durch „/“.",
    gone: "Der Vertrag hat dieses Feld nicht.",
    noField: "Der Vertrag beschreibt kein passendes Feld. Schreiben Sie stattdessen einen Ausdruck.",
    missingField: "Wählen Sie mindestens ein Feld.",
    expression: "Ausdruck",
    expressionHelp: "Er liest die empfangene Nachricht: $.numero für ein Feld, [$.boutique, $.numero], um zwei zu verbinden.",
    missingExpression: "Schreiben Sie einen Ausdruck.",
    wrongAt: ({ line, column }: { line: number | null; column: number | null }) =>
      line === null
        ? "Dieser Ausdruck kann nicht funktionieren."
        : `Fehler in Zeile ${number(line)}${column === null ? "" : `, Spalte ${number(column)}`}.`,
    shorten: "Kennung kürzen",
    shortenHelp: "Sie hat dann immer 16 Zeichen. Das Original wird daneben aufbewahrt.",
    personal:
      "Diese Kennung trägt die DSGVO-Markierung: Sie wird aus personenbezogenen Daten berechnet. Auch gekürzt bezeichnet sie weiterhin dieselbe Person.",
    try: "An der letzten empfangenen Nachricht testen",
    trying: "Test läuft…",
    obtained: "Erhaltene Kennung",
    original: "Original",
    noMessage: "Hier ist noch keine Nachricht dieser Methode aufbewahrt.",
    changing: "Kennung ändern?",
    changes: (methods: string) => `Für ${methods} wurden bereits Nachrichten empfangen.`,
    mayChange: (methods: string) => `Die Produktion hat für ${methods} möglicherweise bereits Nachrichten empfangen.`,
    consequence:
      "Die nächsten Nachrichten haben eine andere Kennung: Neue Datensätze finden die früheren nicht mehr. Bereits empfangene Nachrichten behalten ihre Kennung.",
    saveAnyway: "Trotzdem speichern",
  },

  versions: {
    one: "Version des Vertrags",
    two: "Zwei Versionen des Vertrags",
    version: "Version",
    state: "Status",
    last: "Letzte Nachricht in der Produktion",
    transactions: "Transaktionen",
    see: (version: string) => `${version} ansehen`,
    shown: "(unten angezeigt)",
    given: (version: string) => `Vertrag ${version}`,
    accepted: "Angenommen",
    prepared: "In Vorbereitung",
    noMessage: "Keine",
    noTransaction: "Keine",
    states: {
      ready: (count: number) => `${number(count)} bereit`,
      review: (count: number) => `${number(count)} zu überarbeiten`,
      check: (count: number) => `${number(count)} zu prüfen`,
    },
    saveFirst: "Speichern Sie zuerst, was Sie auf dieser Seite geändert haben.",
    contractOf: (version: string) => `Vertrag von ${version}`,

    changes: (version: string) => `Was sich mit ${version} ändert`,
    changesFrom: (version: string) => `Was sich gegenüber ${version} ändert`,
    looks: { removed: "Entfernt", added: "Hinzugefügt", changed: "Geändert" },
    method: "Methode",
    whole: "Die ganze Nachricht",
    becomes: (before: string, after: string) => `war: ${before}, wird: ${after}`,
    otherType: "ändert den Typ",
    nowOptional: "wird optional",
    nowRequired: "wird Pflicht",
    more: "Weitere Änderungen werden nicht angezeigt.",
    toReview: (fields: string) => `die Transaktion liest ${fields}. Sie muss überarbeitet werden.`,
    toCheck: "die Transaktion muss geprüft werden. Das CRM kann nicht alles wissen, was sie liest.",
    renamed: (former: string, next: string) =>
      `Eine entfernte Methode hat in ${next} vielleicht einen anderen Namen. Sie können ihre Einstellung aus ${former} dorthin kopieren.`,
    copyOf: (method: string) => `Einstellung von ${method} kopieren`,
    copyHelp: "Ihre Kennung und ihre Transaktion werden kopiert, und die gewählte Methode wird freigegeben.",
    copyTo: (version: string) => `Methode von ${version}`,
    chooseMethod: "Wählen Sie eine Methode",
    nowhere: (version: string) => `Alle Methoden von ${version} haben schon eine Transaktion.`,

    addHelp: (version: string) =>
      `Was Sie für ${version} eingestellt haben, wird kopiert. Danach hat jede Version ihre eigenen Einstellungen.`,
    same: (version: string) => `Dieser Vertrag ist derselbe wie der von ${version}. Es gibt nichts hinzuzufügen.`,
    confirmAdd: "Diese Version hinzufügen",

    removeThis: (version: string) => `${version} löschen`,
    onlyOther: (version: string) =>
      `Sobald diese Änderungen in der Produktion angewendet sind, werden nur noch Nachrichten von ${version} angenommen.`,
    lastOf: (version: string, when: string) => `Letzte Nachricht von ${version} in der Produktion: ${when}.`,
    neverOf: (version: string) => `In der Produktion ist keine Nachricht von ${version} angekommen.`,
    noError: "Keine fehlerhafte Nachricht.",
    errors: (count: number) =>
      count === 1
        ? "1 Nachricht ist noch fehlerhaft: Sie kann nicht mehr erneut verarbeitet werden."
        : `${number(count)} Nachrichten sind noch fehlerhaft: Sie können nicht mehr erneut verarbeitet werden.`,
    takesAway: (version: string) =>
      `Die Transaktionen von ${version} werden mit ihr gelöscht. Ihre Nachrichten und Datensätze bleiben.`,

    recognise: "Version erkennen",
    where: "Wo die Version steht",
    whereHelp:
      "Der Absender kann dort v1 oder v2 schreiben, oder die Version, die der Vertrag sich selbst gibt. Sonst vergleicht das CRM die Nachricht mit den Verträgen.",
    nowhereTold: "Die Nachricht nennt sie nicht",
    field: "Feld der Version",
    header: "Header der Version",
    unknown: "Wenn die Version unbekannt ist",
    unknownHelp: "Wenn die Nachricht beide Verträge einhält und nichts sie unterscheidet.",
    policies: {
      error: "Als fehlerhaft markieren",
      oldest: "Wie die älteste behandeln",
      newest: "Wie die neueste behandeln",
    },
  },

  /** How long the messages are kept as they came. */
  retention: {
    title: "Aufbewahrungsdauer der Nachrichten",
    after: "Nach so vielen Tagen",
    what: "Was geschieht",
    actions: { anonymise: "Felder mit „DSGVO“ anonymisieren", erase: "Nachricht löschen" },
    help: {
      anonymise: "Felder, die der Vertrag nicht beschreibt, werden ebenfalls geleert. Die aus diesen Nachrichten erstellten Datensätze ändern sich nicht.",
      erase: "Das Protokoll behält den Dienst, die Methode, das Datum und das Ergebnis. Die aus diesen Nachrichten erstellten Datensätze ändern sich nicht.",
    },
    atMost: (days: number) => `Höchstens ${plural(days, "Tag", "Tage")}: Das ist die Grenze des Unternehmens.`,
    days: (days: number) => plural(days, "Tag", "Tage"),

    maximum: "Höchste Aufbewahrungsdauer der Nachrichten, in Tagen",
    maximumHelp: "Kein Dienst kann seine Nachrichten länger aufbewahren. Ohne Angabe gibt es keine Grenze.",
    saved: "Gespeichert.",
    above: "Dauer dieser Dienste verkürzen?",
    aboveHelp: (max: string) => `Sie bewahren ihre Nachrichten länger auf. Ihre neue Dauer: ${max}.`,
    aboveOne: (service: string, days: string) => `${service}: derzeit ${days}`,
    later: "Die Zahl der betroffenen Nachrichten wird angegeben, wenn diese Änderungen in der Produktion übernommen werden.",
    reduce: "Dauer verkürzen",

    confirm: "Auch bereits empfangene Nachrichten ändern?",
    touched: (count: number) =>
      `${plural(count, "bereits empfangene Nachricht ist betroffen", "bereits empfangene Nachrichten sind betroffen")}: Was unter die DSGVO fällt und das geplante Datum werden neu berechnet.`,
    atOnce: (count: number) =>
      `${plural(count, "Nachricht wird", "Nachrichten werden")} sofort anonymisiert oder gelöscht. Das lässt sich nicht rückgängig machen.`,
    save: "Speichern und neu berechnen",
    received: "Bereits empfangene Nachrichten",

    fresh: "Neu, zu prüfen",
    freshHelp: (version: string) => `Einige Eigenschaften gab es in ${version} nicht. Geben Sie an, ob sie unter die DSGVO fallen.`,
    freshMethod: (version: string) => `Diese Methode gab es in ${version} nicht. Prüfen Sie alle ihre Eigenschaften und geben Sie an, welche unter die DSGVO fallen.`,
  },

  askDeletion: "Dienst löschen…",
  delete: "Dienst löschen",
  deletes:
    "Seine Einstellungen, seine Adresse und sein Geheimnis werden in dieser Umgebung mit ihm gelöscht. Seine Nachrichten werden abgelehnt; die bereits empfangenen bleiben im Protokoll. Das lässt sich nicht rückgängig machen.",
};
