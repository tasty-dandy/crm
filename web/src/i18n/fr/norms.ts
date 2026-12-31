/** What a field asks of its values: a norm for a text, limits for a number or a date. */
export default {
  title: "Normes",
  intro: "Une norme dit à quoi doit ressembler un texte, comme un numéro de contrat.",
  norm: "Norme",
  none: "Aucune",
  /** Titles of the parts of a list of norms. */
  ofCrm: "Du CRM",
  ofTenant: (tenant: string) => `De ${tenant}`,
  oneOf: (tenant: string) => `Norme de ${tenant}`,

  rule: "Règle",
  pattern: "Regex",
  patternHelp: "La valeur entière doit la respecter.",
  sharedHelp: "Changer la règle vaut pour tous les champs qui l'utilisent.",
  example: "Exemple juste",
  /** Below a field. */
  exampleIs: (example: string) => `Exemple : ${example}`,
  message: "Message",
  messageHelp: "Montré quand la valeur est refusée.",
  messageTranslations: "Traductions facultatives.",
  messageIn: (language: string) => `Message (${language})`,

  try: "Essayer",
  value: "Une valeur",
  accepted: "✓ Acceptée",
  refused: "✕ Refusée",

  add: "Nouvelle norme",
  create: "Créer la norme",
  created: (name: string) => `La norme « ${name} » est créée et choisie. Enregistrez maintenant le champ.`,
  createdAlone: (name: string) => `La norme « ${name} » est créée. Choisissez-la dans un champ « Texte ».`,
  delete: "Supprimer la norme",
  deleted: (name: string) => `La norme « ${name} » est supprimée.`,
  unused: "Aucun champ ne l'utilise.",
  stays: (fields: number): string =>
    fields === 1
      ? "La norme reste tant que ce champ existe, même archivé."
      : "La norme reste tant que ces champs existent, même archivés.",
  nameTaken: (name: string) => `« ${name} » existe déjà : choisissez un autre nom.`,
  changeInCopy:
    "Les réglages de la production sont verrouillés. Changez la norme dans un environnement de test, puis appliquez-la en production.",

  minimum: "Minimum",
  maximum: "Maximum",
  emptyLimit: "Vide : pas de limite.",
  notBefore: "Pas avant",
  notAfter: "Pas après",
  noLimit: "Aucune limite",
  entryDay: "Le jour de la saisie",
  fixedDate: "Une date fixe",
  /** The date itself. */
  firstDay: "Premier jour",
  lastDay: "Dernier jour",

  /** `records`: « 3 comptes ». `partial`: there may be more. */
  off: (records: string, count: number, partial: boolean, norm: boolean) =>
    `${partial ? "Au moins " : ""}${records} ${count === 1 ? "ne respecte" : "ne respectent"} pas ${norm ? "cette norme" : "ces limites"}. Rien n'est bloqué : seule une valeur que l'on change est vérifiée.`,
  /** The name given is already in lower case. */
  see: (count: number, several: string) => (count === 1 ? "Voir la fiche" : `Voir ces ${several}`),
  /** Above a list with only those. */
  listed: (field: string) => `Valeur non conforme : ${field}`,
  seeAll: "Tout voir",
};
