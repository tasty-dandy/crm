import { plural } from "../words.ts";

export default {
  title: "Combien de temps les fiches sont gardées",
  intro: "Ensuite, les champs « RGPD » sont vidés et la fiche est archivée. C'est annoncé 30 jours avant.",
  type: "Type de fiche",
  kept: "Durée",
  since: "À compter de",
  soon: "Bientôt concernées",
  actions: "Réglage",
  years: (years: number) => plural(years, "an", "ans"),
  noLimit: "Sans limite",
  lastActivity: "Dernière activité",
  none: "Aucune",
  records: (count: number) => plural(count, "fiche", "fiches"),
  personal: (count: number) => plural(count, "champ « RGPD »", "champs « RGPD »"),
  archived: "Archivé",
  set: "Régler dans Modules",
  setFor: (name: string) => `Régler dans Modules : ${name}`,
  see: (name: string, count: number) =>
    `${name} : ${plural(count, "fiche bientôt concernée", "fiches bientôt concernées")}`,
  /** `empties`: what says who someone is goes. Otherwise, the records are only archived. */
  told: (count: number, empties: boolean) =>
    empties
      ? `${plural(count, "fiche", "fiches")} bientôt ${count > 1 ? "anonymisées" : "anonymisée"}. Sans rien faire, c'est fait à la date indiquée.`
      : `${plural(count, "fiche", "fiches")} bientôt ${count > 1 ? "archivées" : "archivée"}. Sans rien faire, c'est fait à la date indiquée.`,
  nobody: "Aucune fiche. Une fiche apparaît ici 30 jours avant.",
  activityOn: (day: string) => `Dernière activité le ${day}.`,
  dateOn: (name: string, day: string) => `${name} : ${day}.`,
  dueOn: (day: string, empties: boolean) =>
    empties ? `Anonymisée le ${day}.` : `Archivée le ${day}.`,
  endless: (count: number) =>
    `Cet objet a ${plural(count, "champ « RGPD »", "champs « RGPD »")} et aucune durée. La loi demande une durée limitée.`,
  more: (count: number) => plural(count, "fiche de plus", "fiches de plus"),
  /** After the one before. */
  from: (count: number, day: string, empties: boolean) => {
    const done = empties ? "anonymisée" : "archivée";
    return count > 1 ? `seront ${done}s à partir du ${day}.` : `sera ${done} à partir du ${day}.`;
  },
  undated: (count: number, date: string) =>
    count > 1
      ? `${plural(count, "", "fiches")} n'ont pas de « ${date} » : elles sont gardées tant qu'elle est vide.`
      : `1 fiche n'a pas de « ${date} » : elle est gardée tant qu'elle est vide.`,
  sooner: "Fiches gardées moins longtemps",
  by: (when: string, person: string | null) =>
    person ? `Anonymisée le ${when} par ${person}.` : `Anonymisée le ${when}.`,
  closed: "Cette fiche ne se modifie plus.",
};
