/** The rules that refuse the same record twice, and the archived records like a new one. */
import { number, plural } from "../words.ts";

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
  together: "Champs comparés ensemble",
  togetherHelp: "Un champ vide n'est jamais comparé.",
  /** Name of each line, from 1. */
  field: (index: number) => `Champ ${index}`,
  addField: "Ajouter un champ",
  removeField: "Retirer ce champ",
  comparison: "Comparaison",
  ifDuplicate: "Si c'est un doublon",
  refused: "La fiche est refusée",
  /** Of a rule about the rows of a linked table. */
  shared: "Deux fiches ne pourront plus partager la même valeur.",
  sharedEmail: "Deux contacts ne pourront plus partager un e-mail, comme contact@entreprise.fr.",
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
  /** A field of a rule can also be only alike: then the rule tells people, and refuses nothing. */
  alike: {
    warned: "On prévient",
    warnedHelp: "Une ressemblance peut se tromper : elle ne refuse jamais.",
    /** What the rule finds among the records there are. */
    found: "Ressemblances",
    some: (count: number, more: boolean, records: number) => `${plural(count, "ressemblance", "ressemblances")}${more ? " ou plus" : ""} sur ${plural(records, "fiche", "fiches")}.`,
    none: (records: number) => `Aucune ressemblance sur ${plural(records, "fiche", "fiches")}.`,
    among: (count: number) => `Seules les ${number(count)} dernières fiches sont regardées ici. La règle, elle, vaut pour toutes.`,
    record: "Fiche",
    looksLike: "Ressemble à",
    /** Before a record that looks like others is saved. */
    title: (several: boolean): string => (several ? "Des fiches ressemblent à la vôtre" : "Une fiche ressemble à la vôtre"),
    help: "Est-ce la même ? Rien n'est encore enregistré.",
    archived: "archivée",
    open: "Ouvrir",
    openBeside: (name: string) => `Ouvrir « ${name} » dans un nouvel onglet`,
    back: "Revenir à ma saisie",
    save: "Enregistrer quand même",
    /** In a history, before the name of the record. */
    made: "Fiche ressemblante",
  },
};
