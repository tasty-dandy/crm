/** The programs that work for the members of a company, for whoever manages them. */
import type { Texts } from "../index.ts";
import { number } from "../words.ts";

const connections: Texts["connections"] = {
  title: "API-Verbindungen",
  search: "Name oder Person suchen",
  anyKind: "Alle Typen",
  filters: { active: "Aktive", suspended: "Ausgesetzte", ended: "Abgelaufene", cut: "Getrennte", all: "Alle Status" },
  owner: "Inhaber",
  count: (count) =>
    count === 1 ? "1 Verbindung" : `${count} Verbindungen`,
  none: "Keine Verbindung",
  noneHelp: (agent, key) =>
    `Die Agenten und API-Schlüssel Ihrer Mitglieder erscheinen hier. Um jemandem das Erstellen zu erlauben, aktivieren Sie ${agent} oder ${key} in der Rolle der Person.`,
  openRoles: "Rollen öffnen",
  noMatch: "Keine Verbindung passt",
  noMatchHelp: "Suchen Sie etwas anderes, oder sehen Sie auch die an, die nicht mehr funktionieren.",
  seeAll: "Alle Verbindungen ansehen",
  all: "Alle Verbindungen",
  gone: "Diese Verbindung gibt es nicht",
  made: {
    key: (owner, day) =>
      `API-Schlüssel von ${owner}, erstellt am ${day}.`,
    agent: (owner, day) =>
      `Agent von ${owner}, zugelassen am ${day}.`,
  },
  may: "Was sie tun darf",
  wouldDo: "Was sie wieder tun dürfte",
  over: "Nichts mehr: Sie funktioniert nicht mehr.",
  suspended: (owner) =>
    `Die Rolle von ${owner} erlaubt diese Art von Verbindung nicht mehr. Sie ist ausgesetzt und funktioniert wieder, sobald dieses Recht zurückgegeben wird.`,
  limited: (owner) =>
    `Das ist ihr Zugriffsprofil, begrenzt durch die aktuellen Rechte von ${owner}. Nur der Inhaber ändert dieses Profil, in seinem Bereich.`,
  cutHelp: (owner) =>
    `Diese Verbindung gehört ${owner}. Ihre Aufrufe werden sofort abgelehnt, und sie lässt sich nicht wiederherstellen.`,
  cutOn: (day, name) =>
    name ? `Getrennt am ${day} von ${name}.` : `Getrennt am ${day}.`,
  cutBy: (name) =>
    `von ${name}`,
  toOpen: "Um die API-Verbindungen zu verwalten",
  blocked: "Grenze erreicht",
  limit: "Aufrufgrenze",
  perMinute: "Aufrufe pro Minute, für jede Verbindung",
  limitHelp: (most) =>
    `Darüber werden Aufrufe bis zur nächsten Minute abgelehnt. Höchstens ${most}. Gilt sofort, ohne Änderungspaket.`,
  limitSaved: "Grenze gespeichert.",
  refused: (count, time) =>
    count === 1
      ? `Die Grenze wurde heute überschritten: 1 Aufruf abgelehnt, um ${time}.`
      : `Die Grenze wurde heute überschritten: ${number(count)} Aufrufe abgelehnt, der letzte um ${time}.`,
};

export default connections;
