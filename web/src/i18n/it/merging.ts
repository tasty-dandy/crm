import { number, plural } from "../words.ts";

export default {
  merge: "Unisci",
  title: (name: string) => `Unisci «${name}»`,
  these: (one: string, other: string) => `Unisci «${one}» e «${other}»`,
  intro: "Le due schede diventano una sola. Scelga quella da tenere, poi i valori che differiscono.",
  other: "L'altra scheda",

  differences: "Che cosa differisce",
  field: "Campo",
  kept: "Scheda tenuta",
  thisOne: "Questa",
  keep: (name: string) => `Tieni «${name}»`,
  take: (field: string, value: string) => `${field}: ${value}`,
  noDifference: "Le due schede hanno gli stessi valori.",
  same: (count: number) =>
    count === 1 ? "1 altro campo è identico. Vedilo" : `${number(count)} altri campi sono identici. Vedili`,

  joins: (kept: string) => `Che cosa passa a «${kept}»`,
  what: "Che cosa",
  count: "Quanti",
  outcome: "Poi",
  follows: "Segue la scheda tenuta.",
  total: (count: number) => `${number(count)} in totale.`,
  sameOnBoth: (count: number) => `${number(count)} da entrambe le parti: resta una volta sola.`,
  stops: (count: number) => plural(count, "si ferma.", "si fermano."),

  next: "Continua",
  back: "Indietro",
  onlyOne: "Una sola consentita",
  onlyOneHelp: (what: string) => `«${what}» ne accetta una sola, e ogni scheda ha la sua.`,
  which: "Quale tenere?",
  ofRecord: (name: string) => `Su «${name}»`,

  sure: (other: string, kept: string) => `Unire «${other}» a «${kept}»?`,
  final: "Un'unione non si annulla.",
  finalHelp: (other: string, kept: string) => `«${other}» sarà archiviata e rimanderà a «${kept}».`,
  some: (what: string, count: number) => `${what} (${number(count)})`,
  leaving: (what: string[]) => `Cambiano scheda: ${what.join(", ")}.`,
  stopping: (what: string[]) => `Si fermano: ${what.join(", ")}.`,
  failed: "L'unione non si è conclusa. Non è cambiato nulla.",
  changed: "Una delle due schede è cambiata mentre Lei sceglieva. Controlli di nuovo.",

  merged: "Unita",
  into: "Unita a",
  when: (day: string, by: string | null) => `il ${day}${by ? `, da ${by}` : ""}`,
  onlyRead: "Sola lettura. Non si ripristina. Cercare il suo vecchio numero porta alla scheda tenuta.",
  told: "ha unito questa scheda a un'altra",
  stoppedBy: "Le due schede unite seguivano questo workflow.",
};
