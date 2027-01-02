/** Used by several screens. */
export default {
  colon: " : ",
  optional: "(facultatif)",
  name: "Nom",
  type: "Type",
  required: "Obligatoire",
  yes: "Oui",
  no: "Non",
  notFilled: "Non renseigné",
  administrator: "Administrateur",
  member: "Membre",

  save: "Enregistrer",
  /** On the button itself, while there is nothing to save. */
  isSaved: "Enregistré",
  cancel: "Annuler",
  close: "Fermer",
  edit: "Modifier",
  change: "Changer",
  delete: "Supprimer",
  actions: "Actions",
  remove: "Retirer",
  add: "Ajouter",
  archive: "Archiver",
  restore: "Restaurer",
  retry: "Réessayer",

  editThis: (name: string) => `Modifier ${name}`,
  removeThis: (name: string) => `Retirer ${name}`,
  editing: (name: string) => `Modifier « ${name} »`,
  deleteNamed: (name: string) => `Supprimer « ${name} »`,
  deleting: (name: string) => `Supprimer « ${name} » ?`,
  noWayBack: "On ne pourra pas revenir en arrière.",

  /** A name asked in several languages. */
  inLanguage: (label: string, language: string) => `${label} (${language})`,
  untranslated: (language: string) => `Sans traduction, le nom en ${language} est affiché.`,

  loading: "Chargement…",
  notShown: "Impossible d'afficher cette page",
  unexpected: "Un problème inattendu est survenu.",
  show: "Afficher",
  hide: "Masquer",
  showTyping: "Afficher la saisie",
  hideTyping: "Masquer la saisie",

  leaving: "Quitter sans enregistrer ?",
  leavingLoses: "Vos changements seront perdus.",
  saveAndLeave: "Enregistrer et quitter",
  keepTyping: "Continuer la saisie",
  leave: "Quitter sans enregistrer",

  readOnly: "Lecture seule.",
  /** `purpose`: « Pour modifier les comptes ». */
  askAccess: (purpose: string, tenant: string) =>
    `${purpose}, demandez l'accès à un administrateur de ${tenant}.`,

  justNow: "À l'instant",
  today: "Aujourd'hui",
  yesterday: "Hier",
};
