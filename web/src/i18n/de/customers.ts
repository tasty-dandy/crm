/** Customer accounts, and what they may use. */
import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const customers: Texts["customers"] = {
  title: "Kundenkonten",
  intro: "Geben Sie jedem Kundenkonto, was es zum Anlegen seiner Unternehmen braucht.",
  none: "Noch kein Kundenkonto. Jede Person, die sich registriert, legt ihres an.",
  createdBy: (name, email, when) => `Angelegt von ${name} (${email}). ${when}.`,
  without: "Ohne Ressourcen",
  allocate: "Ressourcen zuteilen",
  allocateThis: "Zuteilen",
  tenants: "Anzahl der Unternehmen",
  tenantsOf: (count, max) =>
    `${count}${max === null ? "" : ` von ${max}`} Unternehmen${max === null ? ", ohne Begrenzung" : ""}`,
  unlimited: "Ohne Begrenzung",
  spaceOf: (used, space) => `${used} von ${space}`,
  unknownUse: "Belegter Speicherplatz unbekannt",
  space: "Speicherplatz für alle, in GB",
  server: "Server der nächsten Unternehmen",
  left: (size) => `${size} noch zuteilbar`,
  noSpace: "Speicherplatz festzulegen",
  over: (left) => `Auf diesem Server sind nur noch ${left} zuteilbar. Sie können fortfahren, aber er könnte voll werden.`,
  fewer: (count) =>
    `Dieses Kundenkonto hat bereits ${plural(count, "Unternehmen", "Unternehmen")}. Keines wird gelöscht, aber es kann keine weiteren anlegen.`,
  less: (used) => `Seine Unternehmen belegen bereits ${used}. Nichts wird gelöscht.`,
  moved: "Seine jetzigen Unternehmen bleiben auf ihrem Server. Nur die nächsten kommen auf diesen.",
  copies: {
    title: "Kopien",
    help: "In einer Kopie lassen sich Einstellungen ausprobieren, ohne die Produktion zu berühren.",
    allowed: "Kopien erlauben",
    count: "Anzahl der Kopien",
    space: "Speicherplatz für alle Kopien, in GB",
    servers: "Server, auf denen Kopien liegen können",
    of: (count: number, max: number | null) =>
      `${plural(count, "Kopie", "Kopien")}${max === null ? ", unbegrenzt" : ` von ${max}`}`,
    over: (server: string, left: string) =>
      `Auf ${server} sind nur noch ${left} für Kopien zu vergeben. Sie können fortfahren, aber der Server könnte voll werden.`,
    fewer: (count: number) =>
      `Dieses Kundenkonto hat bereits ${plural(count, "Kopie", "Kopien")}. Keine wird gelöscht, aber es können keine weiteren erstellt werden.`,
    less: (used: string) => `Die Kopien belegen bereits ${used}. Es wird nichts gelöscht.`,
    levels: { soon_full: "Kopien fast voll", full: "Kopien voll", blocked: "Eingabe in Kopien gesperrt" },
  },
  allocated: (size) => `${size} an Kundenkonten zugeteilt`,
  inUse: "Dieser Server ist Kundenkonten zugeteilt: Er kann nicht entfernt werden.",
  levels: { soon_full: "Fast voll", full: "Speicherplatz voll", blocked: "Eingabe gesperrt" },
  addSpace: "Speicherplatz hinzufügen",
  addSpaceTo: (name) => `Speicherplatz für ${name} hinzufügen`,
  warnings: {
    soon_full: "Der Speicherplatz ist fast voll.",
    full: "Der Speicherplatz ist voll.",
    blocked: "Die Eingabe ist gesperrt.",
    soonHelp: "Fordern Sie mehr Speicherplatz an, bevor die Grenze erreicht ist.",
    fullHelp: (limit) =>
      `Ab ${limit} kann niemand mehr etwas speichern. Sie können keine Unternehmen mehr anlegen.`,
    blockedHelp:
      "Ihre Teams können ansehen und löschen, aber nichts mehr speichern, bis ein Administrator des CRM Speicherplatz hinzufügt.",
    blockedForMembers:
      "Der Speicherplatz Ihres Unternehmens ist voll. Sie können ansehen und löschen, aber nichts mehr hinzufügen oder ändern. Informieren Sie den Administrator Ihres Unternehmens.",
  },
  mine: {
    tenants: "Unternehmen",
    countOf: (count, max) =>
      max === null ? `${count}, ohne Begrenzung` : `${count} von ${max}`,
    space: "Speicherplatz",
    free: (size) => `${size} verfügbar`,
    first: "Legen Sie Ihr erstes Unternehmen an",
    full: (max) =>
      `Ihr Kundenkonto hat seine Grenze erreicht: ${max} Unternehmen. Für ein weiteres wenden Sie sich an den Administrator des CRM.`,
    yoursToGive: "Sie verwalten dieses CRM: Weisen Sie ihm einen Server und Speicherplatz zu.",
    administrator: "Sie verwalten dieses CRM.",
    own: "Ihre eigenen Unternehmen",
    ownHelp: "Um Unternehmen anzulegen, braucht es ein Kundenkonto. Auch Sie können eines haben.",
    noAccess: "Sie haben keinen Zugriff",
    notOpen: "Noch nicht fertig angelegt",
    letIn: "Mir Zugriff geben",
    letInLabel: (tenant) => `Mir Zugriff auf ${tenant} geben`,
    elsewhere: "In anderen Kundenkonten",
  },
  change: (name) => `${name}, Kundenkonto wechseln`,
  admins: {
    title: "Administratoren",
    intro: (customer) => `Sie legen die Unternehmen von ${customer} an und behalten deren Speicherplatz im Blick.`,
    alone: "Niemand sonst verwaltet dieses Kundenkonto. Laden Sie eine zweite Person ein, damit es auch bei Abwesenheit oder Weggang betreut bleibt.",
    removeLabel: (name) => `${name} entfernen`,
    removeTitle: (name) => `${name} entfernen?`,
    removeHelp: (name, customer) =>
      `${name} kann dann für ${customer} keine Unternehmen mehr anlegen und keine Administratoren mehr einladen.`,
    accessKept: "Die Zugriffe auf die Unternehmen ändern sich nicht.",
    join: (customer) => `${customer} verwalten`,
    invitedBy: (name) =>
      `${name} lädt Sie ein, dieses Kundenkonto zu verwalten: Unternehmen anlegen und deren Speicherplatz im Blick behalten.`,
    accept: "Einladung annehmen",
  },
};
export default customers;
