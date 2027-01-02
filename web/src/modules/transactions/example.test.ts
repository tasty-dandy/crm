import { expect, test } from "vitest";
import type { ContractField } from "../../api/types/ContractField.ts";
import type { ContractModel } from "../../api/types/ContractModel.ts";
import type { ContractShape } from "../../api/types/ContractShape.ts";
import { exampleOf } from "./example.ts";

const shape = (more: Partial<ContractShape> = {}): ContractShape => ({
  wraps: [],
  kinds: ["text"],
  format: null,
  nullable: false,
  models: [],
  ...more,
});
const field = (key: string, more: Partial<ContractShape> = {}, required = false): ContractField => ({
  key,
  required,
  documentation: null,
  shape: shape(more),
});
const model = (key: string, fields: ContractField[], parts: string[] = []): ContractModel => ({
  key,
  name: key,
  documentation: null,
  fields,
  parts,
  requires: [],
});
const object = (key: string): Partial<ContractShape> => ({ kinds: ["object"], models: [key] });
const example = (models: ContractModel[], method_field: string | null = "_type") => {
  const body = shape(object(models[0]!.key));
  const methods = [{ name: "commande.creee", documentation: null, body }];
  const contract = { title: null,
    version: null, reserved: [], methods, models };
  return JSON.parse(exampleOf({ contract, method_field }, "commande.creee")) as Record<string, unknown>;
};

test("an example has what the contract says, and its own values when it gives some", () => {
  const order = model("Commande", [
    field("numero", { example: "C-1042" }),
    field("date", { format: "date" }),
    field("urgent", { kinds: ["boolean"] }),
    field("total", { kinds: ["number", "text"] }),
    field("lignes", { ...object("Ligne"), wraps: ["list"] }),
    field("tags", { wraps: ["list"] }),
    field("_sender"),
  ]);
  const line = model("Ligne", [field("article"), field("quantite", { kinds: ["integer"], example: 12 })]);
  expect(example([order, line])).toEqual({
    _type: "commande.creee",
    numero: "C-1042",
    date: "2026-12-30",
    urgent: true,
    total: 1,
    lignes: [{ article: "article", quantite: 12 }],
    tags: ["tags"],
  });
  // A header says the method: nothing is added to the message.
  expect(example([order, line], null)).not.toHaveProperty("_type");
});

test("what contains itself stops, and what is made of others has their fields", () => {
  const client = model("Client", [field("parrain", object("Client")), field("tuteur", object("Client"), true)], ["Personne"]);
  const person = model("Personne", [field("email", { format: "email" })]);
  expect(example([client, person])).toEqual({
    _type: "commande.creee",
    email: "claire.morvan@example.com",
    tuteur: {},
  });
  // Each one has the two next ones: without an end to it, there would be a million.
  const wide = Array.from({ length: 20 }, (_, index) =>
    model(`m${index}`, [field("a", object(`m${index + 1}`)), field("b", object(`m${index + 1}`))]),
  );
  expect(JSON.stringify(example(wide)).length).toBeLessThan(20_000);
});
