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
  allocated: (size) => `${size} an Kundenkonten zugeteilt`,
  inUse: "Dieser Server ist Kundenkonten zugeteilt: Er kann nicht entfernt werden.",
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
  },
};
export default customers;
