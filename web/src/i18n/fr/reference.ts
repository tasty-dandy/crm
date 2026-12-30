/** The records that a module brings with it. */
import { plural } from "../words.ts";

export default {
  structure: "Structure",
  title: "Données de référence",
  one: "Donnée de référence",
  add: "Ajouter une donnée",
  added: "La donnée est ajoutée. Sa fiche est déjà dans la liste de cet environnement.",
  intro: "Ces fiches font partie du module. Elles arrivent en production avec lui.",
  empty: "Aucune. Cet objet arrivera vide en production.",
  remove: "Retirer du module",
  removeTitle: (name: string) => `Retirer « ${name} » du module ?`,
  removeHelp: "Elle ne sera plus livrée. La fiche déjà en production y reste.",
  removed: (name: string) => `« ${name} » ne fait plus partie du module. Sa fiche reste dans la liste.`,
  elsewhere: "Une donnée de référence s'ajoute et se change dans un environnement de test, puis s'applique en production avec son module.",

  /** In the list of the records. */
  stays: "les fiches créées ou modifiées ici ne partent pas en production.",
  origin: "Origine",
  module: "Module",
  changedInTest: "Modifiée en test",
  test: "Test",

  /** On the page of a record. */
  deliveredBy: (module: string) => `Fiche livrée par le module « ${module} ».`,
  changed: "Vous avez changé cette fiche.",
  changedInCopy: "Cette fiche a été changée ici, en test.",
  ofModule: "Dans le module :",
  takeBack: "Reprendre la version du module",
  notBack: "Une nouvelle version du module ne la fait pas revenir.",

  /** Before a version is applied. */
  arriving: "Fiches livrées par les modules",
  addedCount: (count: number) => plural(count, "ajoutée", "ajoutées"),
  corrected: (count: number) => plural(count, "corrigée", "corrigées"),
  kept: (count: number) => plural(count, "gardée, car vous l'avez changée", "gardées, car vous les avez changées"),
  others: (count: number) => `et ${plural(count, "autre", "autres")}`,
  formerly: (name: string) => `avant : ${name}`,
  testStays: (name: string) => `Les fiches de test restent dans « ${name} ».`,
};
