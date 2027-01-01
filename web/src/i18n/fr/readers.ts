/** Changing a view that connections read: whoever does it is told first. */
import { plural } from "../words.ts";

export default {
  title: "Des connexions lisent ce que vous changez",
  removeColumn: (column: string) => `Retirer la colonne « ${column} » ?`,
  read: (count: number, view: string) =>
    `${plural(count, "connexion de cet environnement a lu", "connexions de cet environnement ont lu")} la vue « ${view} » ces 30 derniers jours.`,
  /** After the other, when the view stays. */
  without: (connections: number, columns: string[]) => {
    const they = connections === 1 ? "Elle ne recevra plus" : "Elles ne recevront plus";
    return columns.length === 1 ? `${they} cette colonne.` : `${they} ces colonnes : ${columns.join(", ")}.`;
  },
  /** The same, when it goes away. */
  gone: (connections: number): string =>
    connections === 1 ? "Elle n'y aura plus accès." : "Elles n'y auront plus accès.",
  onlyCount: "Seul leur nombre est montré : ni leurs noms, ni leurs propriétaires.",
  connection: "Connexion",
  lastRead: "Dernière lecture",
  saveAnyway: "Enregistrer quand même",
  losses: {
    column: (name: string) => `Colonne « ${name} » retirée`,
    menu: "La page quitte le menu",
    list: "La liste quitte la page",
    page: "La page est supprimée",
    object: (name: string) => `L'objet « ${name} » est retiré`,
    module: (name: string) => `Le module « ${name} » est retiré`,
  },
  /** Before putting a version in production. */
  broken: "Des connexions lisent des vues qui changent.",
  brokenHelp:
    "Elles ne recevront plus ce qui est retiré. Prévenez leurs propriétaires avant d'appliquer.",
  view: "Vue",
  whatChanges: "Ce qui change",
  readBy: "Lue ces 30 derniers jours par",
  by: (count: number, names: string | null) =>
    names ? `${plural(count, "connexion", "connexions")} : ${names}` : plural(count, "connexion", "connexions"),
  applyAnyway: "Appliquer quand même",
};
