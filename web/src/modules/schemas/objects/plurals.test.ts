import { expect, test } from "vitest";
import type { Language } from "../../../api/types/Language.ts";
import { followed, pluralOf } from "./plurals.ts";

const EXPECTED: Record<Language, Record<string, string>> = {
  fr: {
    Ticket: "Tickets",
    Travail: "Travaux",
    "Compte client": "Comptes clients",
    "Bon de commande": "Bons de commande",
    "Demande d'installation": "Demandes d'installation",
    "Service après-vente": "Services après-vente",
    "Taux de TVA": "Taux de TVA",
    SAV: "SAV",
  },
  en: {
    Case: "Cases",
    Opportunity: "Opportunities",
    "Purchase order": "Purchase orders",
    "Bill of lading": "Bills of lading",
  },
  es: {
    Ticket: "Tickets",
    Solicitud: "Solicitudes",
    "Cuenta principal": "Cuentas principales",
    "Orden de compra": "Órdenes de compra",
    País: "Países",
  },
  de: { Anfrage: "Anfragen", "Offene Rechnung": "Offene Rechnungen", Ticket: "Tickets", Vertrag: "" },
  it: {
    Contratto: "Contratti",
    Pratica: "Pratiche",
    "Ordine di acquisto": "Ordini di acquisto",
    Attività: "Attività",
    Negozio: "Negozi",
    Ticket: "Ticket",
  },
};

test.each(Object.keys(EXPECTED) as Language[])("plurals in %s", (language) => {
  const names = Object.keys(EXPECTED[language]);
  const found = names.map((name) => [name, pluralOf(name, language)]);
  expect(Object.fromEntries(found)).toEqual(EXPECTED[language]);
  expect(pluralOf(" ", language)).toBe("");
});

test("a plural follows its name until someone writes it", () => {
  const first = followed({}, {}, { fr: "Ticket" });
  expect(first).toEqual({ fr: "Tickets" });
  const both = followed(first, { fr: "Ticket" }, { fr: "Demande", en: "Request" });
  expect(both).toEqual({ fr: "Demandes", en: "Requests" });
  const written = { ...both, fr: "Mes demandes" };
  const after = followed(written, { fr: "Demande", en: "Request" }, { fr: "Cas", en: "Case" });
  expect(after).toEqual({ fr: "Mes demandes", en: "Cases" });
});
