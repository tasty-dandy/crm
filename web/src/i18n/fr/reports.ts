/** The page of the reports: each one is a table, placed on it by an administrator. */
import arrange from "./arrange.ts";
import pages from "./pages.ts";

export default {
  title: "Rapports",
  customize: "Personnaliser",
  create: "Créer un rapport",
  createHelp:
    "Un rapport montre les fiches qui remplissent un guard, avec les colonnes que vous choisissez.",
  none: "Aucun rapport pour l'instant",
  noneHelp: "Un administrateur les crée pour toute l'entreprise.",
  noneForYou: "Aucun rapport ne vous est proposé : ils portent sur des fiches auxquelles vous n'avez pas accès.",
  unknown: "Ce rapport n'existe pas, ou vous n'y avez pas accès.",
  /** `guard`: « Statut est Prospect ». */
  guard: (guard: string) => `Guard : ${guard}`,
  all: "Sans guard : toutes les fiches",
  /** After « 4 comptes ». */
  allowed: "que vous avez le droit de voir",
  empty: "Aucune fiche à montrer",
  emptyHelp: "Aucune fiche que vous avez le droit de voir ne remplit ce guard :",
  emptyAll: "Vous n'avez encore le droit de voir aucune de ces fiches, ou il n'y en a pas.",
  sortBy: (column: string) => `Trier par « ${column} »`,
  seenBy: "Tout le monde. Un rapport n'est proposé qu'à ceux qui ont le droit de voir ses fiches.",

  /** Instead of those about records, in `arrange`. */
  arrange: {
    ...pages.arrange,
    asItCame: "Aucun rapport n'a encore été placé.",
    noLongerAsItCame: "Des rapports ont été placés.",
    emptySection: "Ajoutez un rapport avec « + » : chaque tableau placé ici en est un.",
    noneSet: "Aucun tableau ne va ici pour l'instant. Créez-en un avec « Nouveau widget ».",
    refused: "Ne sont pas des tableaux",
    refusals: {
      ...arrange.refusals,
      report: "Un rapport est un tableau. Changez sa forme en « Tableau ».",
    },
  },
};
