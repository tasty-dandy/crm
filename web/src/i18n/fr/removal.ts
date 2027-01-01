/** What goes away with a module, an object or a table, and what is archived. */
export default {
  quoted: (name: string) => `« ${name} »`,
  goesWith: "Ce qui part avec",
  alone: "Rien d'autre ne part avec.",
  changes: "Ce qui change ailleurs",
  later:
    "La production ne change pas encore. Si elle contient des fiches, vous choisirez de les archiver ou de les supprimer pour de bon au moment de la mise en production.",
  archives: "Archivés",
  notice: "Archivé. Ses données sont gardées en production.",
  noticeHere: "Archivé. Ses données sont gardées.",
  lookOnly: "Vous pouvez regarder ce qu'il contient. Rien ne se modifie tant qu'il est archivé.",
  archiving: "Archivage",
  on: "Le",
  by: "Par",
  kept: "Données gardées",
  restore: "Rétablir",
  erase: "Supprimer pour de bon",
  openFirst: "Pour le rétablir, commencez à modifier les réglages de cet environnement.",
  elsewhere: "Un module se rétablit dans un environnement de test, puis s'applique en production.",
  withModule: "Le module est archivé : rétablissez-le d'abord.",
  restoring: (name: string) => `Rétablir « ${name} » ?`,
  comeBack: (names: string) =>
    `Dans cet environnement, voici ce qui revient, sans aucune fiche : ${names}.`,
  inProduction: (held: string) => `La production retrouvera ${held} quand vous l'appliquerez.`,
  needsToo: (name: string, needed: string) =>
    `« ${name} » a besoin de ${needed}, archivé aussi. Tout sera rétabli ensemble.`,
  restoreAll: (count: number): string => (count === 2 ? "Rétablir les deux" : "Tout rétablir"),
  restored: {
    module: "Le module est rétabli.",
    object: "L'objet est rétabli.",
    table: "La table est rétablie.",
  },
  erasing: (name: string) => `Supprimer « ${name} » pour de bon ?`,
  erasingHelp: (held: string) =>
    `Quand vous l'appliquerez, la production perdra ${held}. Une sauvegarde est faite juste avant. La clé redevient libre.`,
  erasingEmpty: "La clé redevient libre.",
  seeModule: "Voir le module archivé",
  seeObject: "Voir l'objet archivé",
  rowsOf: (table: string) => `1 ligne de « ${table} »`,
  contains: (held: string) => `La production contient ${held} : que faire ?`,
  archiveHelp: "Il disparaît des écrans. Les données restent et peuvent revenir.",
  eraseHelp: "Les données sont effacées. Une sauvegarde est faite juste avant.",
  neverErased: "Des fiches ont des informations dedans : elles sont gardées. Vous pouvez seulement l'archiver.",
  alreadyArchived:
    "Il est déjà archivé. Pour le garder, rétablissez-le dans l'environnement de test, ou abandonnez ce changement.",
  comesBack: (held: string) =>
    `La production retrouve ${held}, avec leur historique. Les rôles retrouvent les droits qu'ils avaient. Une sauvegarde est faite juste avant.`,
};
