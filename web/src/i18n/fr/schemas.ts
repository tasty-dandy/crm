/** Custom properties. */
export default {
  toEdit: "Pour modifier les propriétés",
  types: {
    text: "Texte",
    number: "Nombre",
    date: "Date",
    boolean: "Oui ou non",
    list: "Liste de valeurs",
    link: "Lien vers un objet",
    object: "Groupe de champs",
  },
  format: "Format",
  formats: {
    single_line: "Ligne simple",
    multiline: "Plusieurs lignes",
    mermaid: "Schéma Mermaid",
  },
  formatHelp: {
    single_line: "Une zone de saisie sur une ligne.",
    multiline: "Une grande zone, sur toute la largeur.",
    mermaid: "Le texte du schéma se tape, le schéma s'affiche en dessous, sur toute la largeur.",
  },
  diagram: "Schéma",
  diagramOf: (name: string) => `Schéma : ${name}`,
  diagramExample: "Exemple : flowchart LR, puis à la ligne A[Devis] --> B[Commande]",
  /** `line`: where to look, if it is known. */
  notDrawn: (line: number | null): string =>
    line === null ? "Ce schéma ne peut pas être dessiné." : `Ce schéma ne peut pas être dessiné : vérifiez la ligne ${line}.`,
  keptAnyway: "Le texte sera gardé tel quel.",

  groupDeletedToo: "Les champs de ce groupe seront supprimés aussi.",

  example: "Exemple : Chiffre d'affaires",
  typeHelp: "Le type peut changer tant qu'aucune fiche n'a de valeur dans ce champ.",
  typeInUse: "Des fiches ont déjà une valeur dans ce champ : son type ne peut plus changer.",
  groupExample:
    "Exemple : des sites, avec une ville et une surface. Vous choisirez ses champs juste après.",
  repeatable: "Répétable dans une fiche",
  several: "Plusieurs valeurs possibles",
  personal: "Donnée personnelle (RGPD)",
  personalHelp:
    "Permet de reconnaître quelqu'un. Dans la fiche d'un contact, la valeur est vidée quand la personne est anonymisée.",
  personalGroup: "Oui, comme le groupe qui contient ce champ.",
  /** In a diagram. */
  personalShort: "RGPD",

  addTo: (name: string) => `Ajouter : ${name}`,
  addRow: "Ajouter une ligne",
  addValue: "Ajouter une valeur",
  emptyList: "Liste encore vide",

  /** Lists of types, such as those of the addresses. */
  deletedType: "Type supprimé",

  /** Fields that only tell the end of their values. */
  masked: {
    hide: "Masquer",
    copy: "Copier",
    copied: "Copié.",
    /** In the history of a record, after the name of a person. */
    shown: (field: string) => `a affiché le champ « ${field} »`,
    given: (field: string, service: string) => `a donné le champ « ${field} » à « ${service} »`,
    another: (field: string) => `Nouvelle valeur pour « ${field} »`,
    kept: (now: string) => `Actuellement : ${now}. Elle reste si vous ne saisissez rien.`,
    clear: "Vider",
    cleared: "La valeur sera effacée à l'enregistrement.",
    keep: "Garder la valeur actuelle",
    unmask: "Tout le monde verra ces valeurs",
    unmaskHelp: "Les valeurs de ce champ ne seront plus masquées : toutes les personnes qui voient la fiche les verront en entier, historique compris.",
    unmaskAnyway: "Ne plus masquer",
  },
};
