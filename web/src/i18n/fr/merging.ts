/** Two records that become one. */
import { number, plural } from "../words.ts";

export default {
  merge: "Fusionner",
  title: (name: string) => `Fusionner « ${name} »`,
  /** In a list of records that are the same one. */
  these: (one: string, other: string) => `Fusionner « ${one} » et « ${other} »`,
  intro: "Les deux fiches n'en font plus qu'une. Choisissez celle que vous gardez, puis les valeurs qui diffèrent.",
  other: "L'autre fiche",

  differences: "Ce qui diffère",
  field: "Champ",
  kept: "Fiche gardée",
  thisOne: "Celle-ci",
  keep: (name: string) => `Garder « ${name} »`,
  /** What a screen reader says of a value. */
  take: (field: string, value: string) => `${field} : ${value}`,
  noDifference: "Les deux fiches ont les mêmes valeurs.",
  same: (count: number) =>
    count === 1 ? "1 autre champ est identique. Le voir" : `${number(count)} autres champs sont identiques. Les voir`,

  /** What leaves the record that goes. */
  joins: (kept: string) => `Ce qui rejoint « ${kept} »`,
  what: "Quoi",
  count: "Nombre",
  outcome: "Ensuite",
  follows: "Suit la fiche gardée.",
  total: (count: number) => `${number(count)} au total.`,
  sameOnBoth: (count: number) => `${number(count)} en double, à garder une seule fois.`,
  stops: (count: number) => plural(count, "s'arrête.", "s'arrêtent."),

  next: "Continuer",
  back: "Retour",
  onlyOne: "Une seule permise",
  onlyOneHelp: (what: string) => `« ${what} » n'accepte qu'une valeur, et chaque fiche a la sienne.`,
  which: "Laquelle garder ?",
  ofRecord: (name: string) => `Sur « ${name} »`,

  sure: (other: string, kept: string) => `Fusionner « ${other} » dans « ${kept} » ?`,
  final: "Une fusion ne s'annule pas.",
  finalHelp: (other: string, kept: string) => `« ${other} » sera archivé, et renverra vers « ${kept} ».`,
  /** « Adresses (2) ». */
  some: (what: string, count: number) => `${what} (${number(count)})`,
  leaving: (what: string[]) => `Changent de fiche : ${what.join(", ")}.`,
  stopping: (what: string[]) => `S'arrêtent : ${what.join(", ")}.`,
  failed: "La fusion n'a pas pu se terminer. Rien n'a changé.",
  changed: "Une des deux fiches a changé pendant que vous choisissiez. Vérifiez de nouveau.",

  /** On the record that was merged. */
  merged: "Fusionnée",
  into: "Fusionnée dans",
  /** After the name of the one that was kept. */
  when: (day: string, by: string | null) => `le ${day}${by ? `, par ${by}` : ""}`,
  onlyRead: "En lecture seule. Ne se restaure pas. Chercher son ancien numéro mène à la fiche gardée.",
  /** In a history, after the name of who did it. */
  told: "a fusionné cette fiche avec une autre",
  stoppedBy: "Les deux fiches fusionnées suivaient ce workflow.",
};
