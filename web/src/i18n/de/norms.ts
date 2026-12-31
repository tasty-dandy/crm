import type { Texts } from "../index.ts";

const norms: Texts["norms"] = {
  title: "Normen",
  intro: "Eine Norm legt fest, wie ein Text aussehen muss, zum Beispiel eine Vertragsnummer.",
  norm: "Norm",
  none: "Keine",
  ofCrm: "Des CRM",
  ofTenant: (tenant) => `Von ${tenant}`,
  oneOf: (tenant) => `Norm von ${tenant}`,

  rule: "Regel",
  pattern: "Regex",
  patternHelp: "Der ganze Wert muss ihr entsprechen.",
  sharedHelp: "Eine geänderte Regel gilt für alle Felder, die sie verwenden.",
  example: "Richtiges Beispiel",
  exampleIs: (example) => `Beispiel: ${example}`,
  message: "Meldung",
  messageHelp: "Erscheint, wenn der Wert abgelehnt wird.",
  messageTranslations: "Übersetzungen sind freiwillig.",
  messageIn: (language) => `Meldung (${language})`,

  try: "Ausprobieren",
  value: "Ein Wert",
  accepted: "✓ Angenommen",
  refused: "✕ Abgelehnt",

  add: "Neue Norm",
  create: "Norm anlegen",
  created: (name) => `Die Norm „${name}“ ist angelegt und ausgewählt. Speichern Sie jetzt das Feld.`,
  createdAlone: (name) => `Die Norm „${name}“ ist angelegt. Wählen Sie sie in einem Feld „Text“ aus.`,
  delete: "Norm löschen",
  deleted: (name) => `Die Norm „${name}“ wurde gelöscht.`,
  unused: "Kein Feld verwendet sie.",
  stays: (fields) =>
    fields === 1
      ? "Die Norm bleibt, solange es dieses Feld gibt, auch archiviert."
      : "Die Norm bleibt, solange es diese Felder gibt, auch archiviert.",
  nameTaken: (name) => `„${name}“ gibt es bereits: Wählen Sie einen anderen Namen.`,
  changeInCopy:
    "Die Einstellungen der Produktion sind gesperrt. Ändern Sie die Norm in einer Testumgebung und übernehmen Sie sie dann in die Produktion.",

  minimum: "Minimum",
  maximum: "Maximum",
  emptyLimit: "Leer: keine Grenze.",
  notBefore: "Nicht vor",
  notAfter: "Nicht nach",
  noLimit: "Keine Grenze",
  entryDay: "Tag der Eingabe",
  fixedDate: "Festes Datum",
  firstDay: "Erster Tag",
  lastDay: "Letzter Tag",

  off: (records, count, partial, norm) =>
    `${partial ? "Mindestens " : ""}${records} ${count === 1 ? "entspricht" : "entsprechen"} ${norm ? "dieser Norm" : "diesen Grenzen"} nicht. Nichts ist gesperrt: Nur ein Wert, den jemand ändert, wird geprüft.`,
  see: (count, several) => (count === 1 ? "Eintrag ansehen" : `Diese ${several} ansehen`),
  listed: (field) => `Nicht regelkonform: ${field}`,
  seeAll: "Alles ansehen",
};
export default norms;
