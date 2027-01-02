/** Buttons that a company sets, on a widget or at a step of a workflow. */
export default {
  /** The settings that all of them have. */
  confirmation: "Confirmation",
  /** With the roles too, at a step of a workflow. */
  rules: "Confirmation et droits",
  confirm: "Demander « Êtes-vous sûr ? »",
  confirmHelp: "Rien ne se passe tant que la personne n'a pas confirmé.",
  confirmWithFields: "Ce bouton ouvre déjà une fenêtre pour ses champs : la question s'y affiche. Il n'y en a pas de deuxième.",
  question: "Question (facultative)",
  who: "Qui peut cliquer",
  whoHelp: "Sans rôle coché, tous ceux qui peuvent modifier la fiche. Avec des rôles cochés, eux seuls, même s'ils ne peuvent pas la modifier. Il faut toujours pouvoir voir la fiche. Un administrateur peut toujours cliquer.",
  unknownRole: "Rôle inconnu ici",
  unknownRoleHelp: "Il n'existe pas dans cet environnement. Décochez-le, ou créez le rôle voulu et cochez-le.",

  /** On a record. */
  sure: "Êtes-vous sûr ?",
  done: "C'est fait.",

  /** The widget. */
  does: "Ce qu'il déclenche",
  event: "Évènement",
  noEvent: "Aucun évènement ici. Créez-en un dans son module, ou dans un module dont il a besoin.",
  condition: "Seulement si",
  noCondition: "Toujours",
  otherwise: "Sinon, afficher",
  values: "Ce que l'évènement transmet",
  valuesHelp: "La fiche affichée et la personne qui clique sont toujours transmises.",
  noFields: "La fiche affichée et la personne qui clique. Cet évènement n'a pas d'autre champ.",
  modes: {
    empty: "Laisser vide",
    ask: "Demander à la personne",
    constant: "Valeur fixe",
    copy: "Copiée d'une fiche",
    text: "Texte à composer",
  },
  askedThen: "Une fenêtre le demandera au moment du clic.",
  leftEmpty: "L'évènement partira sans ce champ.",
  effect: "Son seul effet",
  sends: (event: string) => `Il déclenche l'évènement « ${event} ».`,
  changesNothing: "Il ne modifie rien sur la fiche.",
  workflow: (name: string) => `Workflow « ${name} »`,
  automation: (name: string) => `Automatisme « ${name} »`,
  starts: "démarrage",
  atStep: (step: string) => `étape « ${step} »`,
  unheard: "Rien n'écoute cet évènement pour le moment. Le bouton marche quand même : le clic se voit dans l'historique de la fiche.",

  /** In the journal. */
  asks: "Champs demandés",
  roles: (count: number) => (count > 1 ? `${count} rôles` : "1 rôle"),
};
