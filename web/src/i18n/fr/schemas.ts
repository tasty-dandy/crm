/** Custom properties. */
export default {
  toEdit: "Pour modifier les propriétés",
  types: {
    text: "Texte",
    number: "Nombre",
    date: "Date",
    boolean: "Oui ou non",
    choice: "Choix dans une liste",
    object: "Groupe de champs",
  },

  groupDeletedToo: "Les champs de ce groupe seront supprimés aussi.",

  possibleChoices: "Choix possibles",
  choice: (position: number) => `Choix ${position}`,
  addChoice: "Ajouter un choix",
  removeChoice: (position: number) => `Retirer le choix ${position}`,

  example: "Exemple : Chiffre d'affaires",
  typeHelp: "Le type ne pourra plus changer ensuite.",
  groupExample:
    "Exemple : des sites, avec une ville et une surface. Vous choisirez ses champs juste après.",
  repeatable: "Répétable dans une fiche",
  several: "Plusieurs valeurs possibles",

  addTo: (name: string) => `Ajouter : ${name}`,
  addRow: "Ajouter une ligne",
  addValue: "Ajouter une valeur",

  /** Lists of types, such as those of the addresses. */
  deletedType: "Type supprimé",
};
