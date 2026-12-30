import { expect, test } from "vitest";
import type { DeliveredField } from "../api/types/DeliveredField.ts";
import { recordText } from "./deliveries.ts";

const field = (name: string, kind: string, before: unknown, after: unknown, short = true) =>
  ({ labels: { fr: name }, kind, short, before, after }) as DeliveredField;

test("a record is told with what changes", () => {
  expect(recordText({ name: "Maintenance", old_name: null, fields: [] })).toBe("Maintenance");
  const fields = [
    field("Prix", "number", 79, 85),
    field("Unité", "list", null, { fr: "Mois" }),
    field("Mots", "text", null, null, false),
  ];
  expect(recordText({ name: "Équipe +", old_name: "Équipe", fields })).toBe(
    "Équipe +, avant : Équipe, Prix : 79 → 85, Unité : vide → Mois, Mots : modifié",
  );
});

test("of one that is kept, only what stays is told", () => {
  const fields = [field("Prix", "number", 450, 520), field("Actif", "boolean", true, null)];
  expect(recordText({ name: "Formation", old_name: "Cours", fields }, true)).toBe(
    "Formation, Prix : 520, Actif : Non renseigné",
  );
});
