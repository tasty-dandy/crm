/** The records of the objects that a company makes: nothing depends on their names. */
import { plural } from "../words.ts";

export default {
  kind: {
    edit: "Modifier la fiche",
    toEdit: "Pour créer ou modifier ces fiches",
    archived: "Fiche archivée.",
    nowArchived: "La fiche est maintenant archivée.",
    nowRestored: "La fiche est restaurée.",
    unknown: "Fiche introuvable",
    unknownHelp: "Vérifiez l'adresse, ou cherchez la fiche dans la liste.",
  },
  list: {
    search: "Rechercher un nom",
    create: "Nouvelle fiche",
    noneArchived: "Aucune fiche archivée",
    seeArchived: "Voir les fiches archivées",
    seeAll: "Revenir à la liste",
    welcome: "Aucune fiche pour l'instant",
    welcomeHelp: "Créez la première. Un nom suffit.",
    noMatch: "Aucune fiche ne correspond",
    noMatchHelp: "Essayez un autre nom, ou moins de filtres.",
    count: (count: number) => plural(count, "fiche", "fiches"),
  },
  archivedOf: (title: string) => `${title} : fiches archivées`,
  createdAt: "Créée le",
  updatedAt: "Modifiée le",
  sorts: {
    name: "Nom, de A à Z",
    nameBackwards: "Nom, de Z à A",
    lastCreated: "Les dernières créées",
    firstCreated: "Les premières créées",
    lastUpdated: "Les dernières modifiées",
  },

  create: "Créer la fiche",
  toCreate: "Pour créer une fiche",
  askedForEach: (tenant: string) => `Demandé par ${tenant} pour chaque fiche.`,
  restLater: "Le reste se complète ensuite, depuis la fiche.",
};
