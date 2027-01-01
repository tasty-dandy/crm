/** What relates two records of any objects, and its types. */
import { plural } from "../words.ts";

export default {
  title: "Liaisons",
  type: "Type de liaison",
  types: "Types de liaison",
  typesOf: (module: string) => `Types de liaison du module « ${module} »`,
  newType: "Nouveau type de liaison",
  seeAll: "Voir tous les types",
  none: "Aucun type de liaison.",
  intro: "Une liaison relie deux fiches, du même objet ou non : « Apporté par », « Partenaire de ». Elle s'ajoute aussi en production.",
  /** In the production, where the other settings cannot be changed. */
  inProduction: "Les objets, les pages et les automatismes se modifient dans une copie. Les types de liaison se modifient ici.",
  between: "Entre",
  /** In the table of the types. */
  oneWay: "Dans un sens",
  otherWay: "Dans l'autre",
  usage: "Utilisée",
  never: "jamais",
  used: (count: number) => plural(count, "fois", "fois"),
  usedHelp: (times: string) => `Utilisé ${times} : il s'archive, et ses objets ne changent plus.`,
  /** Its relations were all removed. */
  usedBefore: "plus aujourd'hui",
  usedBeforeHelp: "A déjà servi : il s'archive, et ses objets ne changent plus.",
  neverUsed: "Jamais utilisé : il peut encore tout changer, ou être supprimé.",
  archivedType: "Archivé : ses liaisons restent visibles, et personne n'en ajoute.",
  archived: "Archivé",
  deleteType: "Supprimer le type",
  one: "Une seule",
  many: "Plusieurs",
  noCondition: "Aucune condition",
  /** What « one » or « several » means for these objects. */
  can: (from: string, to: string, several: boolean) =>
    several
      ? `Une fiche « ${from} » peut être reliée à plusieurs fiches « ${to} ».`
      : `Une fiche « ${from} » est reliée à une seule fiche « ${to} ».`,
  /** On the page of a record. */
  relation: "Liaison",
  record: "Fiche",
  middle: "Au milieu",
  relate: "Relier à une fiche",
  empty: "Aucune liaison.",
  /** One of the two records no longer meets what the type asks. */
  offGuard: "Hors conditions",
  offGuardHelp: "« Hors conditions » : une des deux fiches ne remplit plus la condition de la liaison. La liaison reste.",
  which: "Quelle liaison",
  noneOffered: "Aucune liaison n'est possible pour cette fiche.",
  whichRecord: "Quelle fiche",
  search: "Chercher par nom",
  noMatch: "Aucune fiche ne correspond.",
  onlyThose: (guard: string) => `Seules les fiches qui remplissent « ${guard} » sont proposées.`,
  submit: "Relier",
  removing: "Retirer la liaison ?",
  /** Ended by a full stop, then by what its history keeps. */
  noLonger: (relation: string, record: string) => `${relation} : ${record}. Les deux fiches restent`,
  middleArchived: (object: string) => `La fiche « ${object} » qui va avec sera archivée.`,

  /** In the history, after the name of who did it. */
  did: {
    added: (name: string | null) => (name ? `a ajouté une liaison « ${name} »` : "a ajouté une liaison"),
    changed: (name: string | null) => (name ? `a modifié la liaison « ${name} »` : "a modifié une liaison"),
    removed: (name: string | null) => (name ? `a retiré la liaison « ${name} »` : "a retiré une liaison"),
  },
  /** Where a version is put in production. */
  replaces: "Ce type de liaison existe déjà en production : il est remplacé, et ses liaisons restent.",
};
