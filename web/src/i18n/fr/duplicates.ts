/** The rules that refuse the same record twice, and the archived records like a new one. */
import { plural } from "../words.ts";

export default {
  /** Group of the rules in the grid of an object. */
  title: "Dédoublonnage",
  kind: (table: string) => `Règle de dédoublonnage de « ${table} »`,
  add: "Nouvelle règle de dédoublonnage",
  create: "Créer la règle",
  created: (name: string) => `La règle « ${name} » est créée.`,
  delete: "Supprimer la règle",
  deleted: (name: string) => `La règle « ${name} » est supprimée.`,
  deleting: "Les doublons seront de nouveau possibles. Aucune fiche ne change.",
  together: "Champs identiques ensemble",
  togetherHelp: "Un champ vide n'est jamais comparé.",
  /** Name of each line, from 1. */
  field: (index: number) => `Champ ${index}`,
  addField: "Ajouter un champ",
  removeField: "Retirer ce champ",
  comparison: "Comparaison",
  ifDuplicate: "Si c'est un doublon",
  refused: "La fiche est refusée",
  /** What the rule finds among the records there are. */
  today: "Aujourd'hui",
  found: "Doublons",
  chooseFirst: "Choisissez d'abord les champs.",
  none: (records: number) => `Aucun doublon sur ${plural(records, "fiche", "fiches")}.`,
  some: (count: number) => `${plural(count, "fiche est", "fiches sont")} en double.`,
  correct: "Corrigez-les d'abord. Le même contrôle est fait avant la mise en production.",
  /** Above what goes to the production. */
  correctThere: "Corrigez-les d'abord en production.",
  /** After the names of the others. */
  hidden: (count: number) => `${plural(count, "fiche", "fiches")} que vous ne voyez pas`,
  more: "Seuls les premiers sont montrés.",
  open: "Ouvrir cette fiche",
  /** A new record is the same as one that was archived. */
  archived: "Une fiche archivée existe déjà",
  /** After its name. */
  archivedOn: (day: string, by: string | null) => `archivée le ${day}${by ? ` par ${by}` : ""}`,
  same: (fields: string) => `Même valeur : ${fields}`,
  which: "Laquelle ?",
  anyway: "Créer quand même",
  copy: "Copier ses informations",
  restore: "La restaurer",
  anywayHelp: "Une nouvelle fiche, sans lien avec l'ancienne.",
  copyHelp: "Votre saisie est complétée avec les siennes. Vous vérifiez, puis vous enregistrez une nouvelle fiche.",
  restoreHelp: "L'ancienne fiche revient, avec son historique. Votre saisie est abandonnée.",
  abandon: "Restaurer l'ancienne fiche ?",
  abandonHelp: "Ce que vous avez saisi ici sera perdu.",
  copied: (name: string) => `Saisie complétée avec « ${name} ». Vérifiez, puis enregistrez : une nouvelle fiche sera créée.`,
  along: (what: string) => `Sera copié aussi : ${what}.`,
  leftOut: (what: string) => `Pas copié, car ce choix n'existe plus : ${what}.`,
  notRestored: "Cette fiche ne peut pas être restaurée.",
  /** In a history, before the name of the record. */
  twin: "Fiche archivée identique",
};
