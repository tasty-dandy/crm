import type { Texts } from "../index.ts";

const texts: Texts["buttons"] = {
  confirmation: "Bestätigung",
  /** With the roles too, at a step of a workflow. */
  rules: "Bestätigung und Rechte",
  confirm: "„Sind Sie sicher?“ fragen",
  confirmHelp: "Es geschieht nichts, solange die Person nicht bestätigt hat.",
  confirmWithFields: "Diese Schaltfläche öffnet bereits ein Fenster für ihre Felder: Die Frage steht darin. Ein zweites Fenster gibt es nicht.",
  question: "Frage (optional)",
  who: "Wer klicken darf",
  whoHelp: "Ohne angekreuzte Rolle alle, die den Eintrag ändern dürfen. Mit angekreuzten Rollen nur diese, auch wenn sie ihn nicht ändern dürfen. Man muss den Eintrag immer sehen dürfen. Ein Administrator darf immer klicken.",
  unknownRole: "Hier unbekannte Rolle",
  unknownRoleHelp: "Sie existiert in dieser Umgebung nicht. Entfernen Sie das Häkchen, oder legen Sie die gewünschte Rolle an und kreuzen Sie sie an.",

  sure: "Sind Sie sicher?",
  done: "Erledigt.",

  does: "Was sie auslöst",
  event: "Ereignis",
  noEvent: "Hier gibt es kein Ereignis. Legen Sie eines in ihrem Modul an oder in einem Modul, das es benötigt.",
  condition: "Nur wenn",
  noCondition: "Immer",
  otherwise: "Sonst anzeigen",
  values: "Was das Ereignis übermittelt",
  valuesHelp: "Der angezeigte Eintrag und die klickende Person werden immer übermittelt.",
  noFields: "Der angezeigte Eintrag und die klickende Person. Dieses Ereignis hat kein weiteres Feld.",
  modes: {
    empty: "Leer lassen",
    ask: "Die Person fragen",
    constant: "Fester Wert",
    copy: "Aus einem Eintrag kopiert",
    text: "Zusammengesetzter Text",
  },
  askedThen: "Ein Fenster fragt beim Klicken danach.",
  leftEmpty: "Das Ereignis wird ohne dieses Feld ausgelöst.",
  effect: "Ihre einzige Wirkung",
  sends: (event) => `Sie löst das Ereignis „${event}“ aus.`,
  changesNothing: "Sie ändert nichts am Eintrag.",
  workflow: (name) => `Workflow „${name}“`,
  automation: (name) => `Automatisierung „${name}“`,
  starts: "Start",
  atStep: (step) => `Schritt „${step}“`,
  unheard: "Derzeit reagiert nichts auf dieses Ereignis. Die Schaltfläche funktioniert trotzdem: Der Klick steht im Verlauf des Eintrags.",

  asks: "Abgefragte Felder",
  roles: (count) => (count === 1 ? "1 Rolle" : `${count} Rollen`),
};
export default texts;
