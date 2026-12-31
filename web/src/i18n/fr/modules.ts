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
  needsHelp: "Vous ne pourrez utiliser que les objets, les listes et les formes des modules cochés.",
  neededBy: "Sert à",
  none: "Aucun module",
  noObjectYet: "Aucun objet",

  empty: "Ce module n'a pas encore d'objet.",
  emptyHelp: "Un objet a sa page et sa liste, comme un compte.",

  newObject: "Nouvel objet",
  addObject: "Ajouter un objet",
  createObject: "Créer l'objet",
  objectCreated: "L'objet est créé. Seul l'administrateur le voit : il peut l'ouvrir aux rôles qu'il choisit.",
  seeRecords: "Voir les fiches",
  plural: "Au pluriel",
  pluralIn: (language: string) => `${language}, au pluriel`,
  /** What every object has, and what can be done with it. */
  supplied: "Fourni par le CRM",
  suppliedFields: "Nom, responsable, dates de création et de modification",
  functions: "Fonctions",
  suppliedFunctions: "Page, liste, archivage, historique",
  listsHelp: "Les listes de ce module, et celles des modules cochés dans « A besoin de ».",

  toEdit: "Pour créer ou changer un module",
  elsewhere:
    "Un module se crée et se change dans un environnement de test, puis s'applique en production.",
  notOpen: "Pour créer ou changer un module, commencez à modifier les réglages de cet environnement.",
};
