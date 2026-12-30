/** The modules that a company makes, and what they need. */
export default {
  add: "Nouveau module",
  create: "Créer le module",
  created: "Le module est créé.",
  oneOf: (tenant: string) => `Module de ${tenant}`,
  testEnvironment: (name: string) => `Environnement de test « ${name} »`,
  description: "Description",
  descriptionIn: (language: string) => `Description (${language})`,

  needs: "A besoin de",
  needsHelp: "Vous ne pourrez utiliser que les objets des modules cochés.",
  neededBy: "Sert à",
  none: "Aucun module",
  noObjectYet: "Aucun objet",

  empty: "Ce module n'a pas encore d'objet.",
  emptyHelp: "Un objet a sa page et sa liste, comme un compte.",

  toEdit: "Pour créer ou changer un module",
  elsewhere:
    "Un module se crée et se change dans un environnement de test, puis s'applique en production.",
  notOpen: "Pour créer ou changer un module, commencez à modifier les réglages de cet environnement.",
};
