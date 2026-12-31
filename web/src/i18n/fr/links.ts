/** The fields that lead to a record of another object. */
export default {
  /** In the settings. */
  to: "Vers",
  pick: "Choisir dans le diagramme",
  picking: "Cliquez dans le diagramme sur l'objet vers lequel mène ce champ.",
  missing: "Un objet manque ? Son module n'est pas coché dans « A besoin de ».",
  /** The guards of a link. */
  constraint: "Contrainte",
  constraintHelp: "La fiche choisie doit remplir ce guard. Sinon, rien ne s'enregistre.",
  noConstraint: "Aucune",
  searchFilter: "Filtre de recherche",
  searchFilterHelp: "La recherche ne propose que les fiches qui remplissent ce guard. Rien n'est refusé.",
  noSearchFilter: "Aucun",
  chooseModules: "Choisir les modules nécessaires",
  saveAndReturn: "Enregistrer et revenir au champ",
  modulesSaved: "Les modules nécessaires sont enregistrés. Reprenez votre champ.",
  /** Of an object seen from that of another module. */
  elsewhere: "Cet objet vient d'un autre module : il se modifie dans sa propre page.",
  elsewhereShort: "Objet d'un autre module",
  ofAnother: "d'un autre module",

  /** In the records. */
  search: (name: string) => `Rechercher dans « ${name} »`,
  noMatch: "Aucune fiche ne correspond.",
  /** Until its name is known. */
  reading: "…",
  hidden: "Fiche que vous ne pouvez pas voir",
  archived: (name: string) => `${name} (archivé)`,
  archivedNote: "Archivé",

  /** What comes with a module only leads to what comes with one. */
  delivered: "Seules les données livrées avec le module peuvent être choisies.",
  noneDelivered: "Aucune donnée livrée ne correspond.",
};
