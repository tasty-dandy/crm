/** A field that the CRM fills in with a number: its counter, and the rule that writes it. */
import { plural } from "../words.ts";

export default {
  next: "Prochain numéro, ici",
  advance: "Avancer",
  advanceTitle: "Avancer le compteur",
  /** With the name of a record. */
  example: (name: string) => `Exemple avec « ${name} »`,
  exampleAlone: "Exemple",
  free: "Essayer ne consomme pas de numéro.",
  nothing: "Rien : la règle ne donne pas de numéro.",
  /** The rule names no counter. */
  same: "Cette règle ne compte pas : deux fiches auront le même numéro, et la deuxième sera refusée.",
  all: "Tous les compteurs",
  none: "Aucun compteur",
  /** After the name of a counter, in a list. */
  detail: (next: string) => `prochain : ${next}`,
  given: "Donné à l'enregistrement. En lecture seule.",
  later: "Donné à l'enregistrement",
  mark: (name: string) => `Marquer « ${name} » ?`,
  /** What marking a field does to the records that are there. */
  marked: (count: number) => `${plural(count, "fiche existe déjà. Elle recevra un numéro", "fiches existent déjà. Elles recevront un numéro, dans l'ordre de leur création")}.`,
  go: "Continuer",
};
