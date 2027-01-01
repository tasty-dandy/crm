/** The rules of the company that refuse an action, and going on in spite of them. */
import { enumeration } from "../words.ts";

export default {
  /** Group of the rules in the grid of an object. */
  title: "Règles « Refuser une action »",
  kind: "Refuser une action",
  add: "Ajouter une règle",
  create: "Ajouter la règle",
  created: (name: string) => `La règle « ${name} » est ajoutée.`,
  delete: "Supprimer la règle",
  deleted: (name: string) => `La règle « ${name} » est supprimée.`,
  deleting: "L'action sera de nouveau permise. Aucune fiche ne change.",
  none: "Aucune règle.",
  /** What a rule does, on its line. */
  when: (action: string, guard: string) => `${action}, refusé si « ${guard} »`,
  toFix: "À corriger",
  /** A field or a role that a rule still has. */
  gone: "Supprimé depuis",
  /** The fields that make the rule refuse, and that it also keeps from being changed. */
  stuck: (fields: string[]) =>
    `Si ${enumeration(fields.map((one) => `« ${one} »`))} déclenche la règle, plus personne ne pourra le corriger : la règle refusera aussi cette modification.`,
  broken: (name: string) => `La règle « ${name} » ne peut plus être vérifiée : elle doit être corrigée. En attendant, elle refuse.`,

  /** Going on all the same. */
  override: "Passer outre…",
  anyway: { create: "Créer quand même", edit: "Modifier quand même", archive: "Archiver quand même", restore: "Restaurer quand même", other: "Continuer quand même" },
  question: (what: string) => `${what} ?`,
  rules: (names: string[]) =>
    `${names.length === 1 ? "Règle : " : "Règles : "}${enumeration(names)}`,
  why: "Motif",
  whyHelp: "Gardé dans l'historique de la fiche.",
  once: "Vaut pour cette action seulement.",
  /** In the history, after the name of who did it. */
  overrode: (rule: string) => `a passé outre la règle « ${rule} »`,
};
