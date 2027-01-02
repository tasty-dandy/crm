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
    file: "Fichier",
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
  searchable: "Trouvable dans la recherche globale",
  searchableHelp: "Ce qu'on tape avec Ctrl+K est aussi cherché dans ce champ.",

  addTo: (name: string) => `Ajouter : ${name}`,
  addRow: "Ajouter une ligne",
  addValue: "Ajouter une valeur",
  emptyList: "Liste encore vide",

  /** Lists of types, such as those of the addresses. */
  deletedType: "Type supprimé",

  /** Fields that only tell the end of their values. */
  approvals: {
    title: "À valider",
    waitingFor: (field: string) => `Changement en attente : ${field}`,
    newValue: (field: string) => `${field} : nouvelle valeur en attente`,
    /** After the name of a person, before the value. */
    proposes: "propose",
    oldStays: "L'ancienne valeur reste utilisée jusqu'à la validation.",
    together: (fields: string) => `${fields} vont ensemble : la réponse vaut pour tous.`,
    alone: "Vous êtes la seule personne de l'entreprise : vous pouvez valider votre propre changement.",
    /** Before the names of roles, or what follows. */
    approvedBy: "Peut être validé par",
    administrator: "un administrateur",
    nobody: "Personne d'autre n'a ce rôle : un administrateur peut valider, ou ajouter un rôle.",
    emptied: "vider ce champ",
    aloneTitle: "Valider votre propre changement ?",
    aloneHelp: "Personne d'autre ne peut le faire pour l'instant. L'historique dira que vous l'avez validé seul.",
    refuseTitle: "Refuser ce changement ?",
    reason: "Motif",
    refuseHelp: (author: string) => `L'ancienne valeur reste. ${author} voit le motif.`,
    refused: (field: string, by: string | null, at: string | null) =>
      `Changement refusé : ${field}${by ? `, par ${by}` : ""}${at ? `, ${at}` : ""}.`,
    alreadyAsked: "Une nouvelle valeur attend déjà une validation.",
    nothing: "Rien à valider",
    nothingHelp: "Les changements à valider par vous apparaîtront ici.",
    record: "Fiche",
    change: "Changement",
    askedBy: "Demandé par",
    /** In the history of a record, after the name of a person. */
    history: {
      created: (field: string) => `a demandé un changement à valider : ${field}`,
      accepted: (field: string) => `a accepté le changement : ${field}`,
      refused: (field: string) => `a refusé le changement : ${field}`,
      withdrawn: (field: string) => `a retiré sa demande de changement : ${field}`,
      cancelled: (field: string) => `a annulé la demande de changement : ${field}`,
      alone: "Validé par son auteur, seul utilisateur de l'entreprise.",
    },
  },
  /** The files of a record. */
  files: {
    none: "Aucun",
    count: (count: string) => `${count} fichiers`,
    notCopied: "Fichier non copié",
    erased: "Effacé",
    erasedNamed: (name: string) => `${name} (effacé)`,
    /** « 1,2 Mo · Claire, hier ». */
    sent: (size: string, by: string, day: string) => `${size} · ${by}, ${day}`,
    open: (name: string) => `Ouvrir ${name}`,
    download: "Télécharger",
    downloadThis: (name: string) => `Télécharger ${name}`,
    add: "Ajouter un fichier",
    addImage: "Déposer une image",
    replace: "Remplacer le fichier",
    replaceImage: "Remplacer l'image",
    /** After the name of the field. */
    largest: (size: string) => `${size} au plus par fichier.`,
    order: "La première sert d'image à la fiche. On les range en les glissant.",
    earlier: (name: string) => `Avancer ${name}`,
    later: (name: string) => `Reculer ${name}`,
    sending: (name: string) => `Envoi de ${name}`,
    stop: "Arrêter",
    stopThis: (name: string) => `Arrêter l'envoi de ${name}`,
    close: (name: string) => `Oublier ${name}`,
    wait: "Un fichier est encore en cours d'envoi.",
    removed: "Retirés depuis moins de 30 jours",
    putBack: "Remettre",
    putBackThis: (name: string) => `Remettre ${name}`,
  },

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

  /** The fields that lead to members or to teams. */
  people: {
    member: "Membre de l'entreprise",
    team: "Équipe",
    add: "Ajouter quelqu'un",
    addTeam: "Ajouter une équipe",
    search: "Chercher un nom",
    noMatch: "Aucun nom ne correspond.",
    only: (team: string) => `Seulement les personnes de l'équipe « ${team} ».`,
    notSeen: "Être choisi ici ne donne pas accès à la fiche.",
    /** In the filter of a list. */
    me: "moi",
    myTeam: "mon équipe",
  },
};
