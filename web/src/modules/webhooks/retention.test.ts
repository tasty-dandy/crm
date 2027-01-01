import { expect, test } from "vitest";
import type { WebhookComparison } from "../../api/types/WebhookComparison.ts";
import { daysOf, freshIn, retentionInput, retentionOf, sameRetention } from "./retention.ts";

test("a number of days is typed, and nothing means for ever", () => {
  expect(daysOf(" 90 ")).toBe(90);
  // The server refuses these, and says why.
  for (const typed of ["0", "1.5", "jamais", "99999999999"]) expect(daysOf(typed), typed).toBe(0);
  for (const typed of ["", " "]) expect(daysOf(typed)).toBeNull();
  expect(retentionInput({ days: "", action: "erase" })).toEqual({ days: null, action: "erase" });
});

test("a new service has what the company usually has", () => {
  const draft = retentionOf(undefined, 30);
  expect(draft).toEqual({ days: "30", action: "anonymise" });
  const saved = retentionOf({ retention_days: 30, retention_action: "erase" }, 90);
  expect(saved).toEqual({ days: "30", action: "erase" });
  expect(sameRetention(draft, saved)).toBe(false);
  expect(sameRetention(saved, { days: " 30", action: "erase" })).toBe(true);
});

test("what the version before does not have is to be read again", () => {
  const field = (field: string, change: "added" | "removed", methods: string[]) => ({
    field,
    change,
    methods,
  });
  const comparison = {
    same: false,
    added: ["commande.payee"],
    removed: [],
    fields: [
      field("client.email", "added", ["commande.creee"]),
      field("lignes.cadeau", "added", ["commande.creee"]),
      field("codes.*.note", "added", ["commande.creee"]),
      field("ancien", "removed", ["commande.creee"]),
    ],
    more: false,
  } as unknown as WebhookComparison;
  const order = freshIn(comparison, "commande.creee");
  expect(order.method).toBe(false);
  for (const path of ["client.email", "lignes[ ].cadeau", "lignes[ ].cadeau.nom", "codes{ }.note"]) {
    expect(order.has(path), path).toBe(true);
  }
  for (const path of ["client", "client.emails", "lignes[ ]", "ancien"]) {
    expect(order.has(path), path).toBe(false);
  }
  expect(freshIn(comparison, "commande.payee").method).toBe(true);
  expect(freshIn(comparison, "stock").has("client.email")).toBe(false);
  expect(freshIn(null, "commande.creee").has("client.email")).toBe(false);
});
