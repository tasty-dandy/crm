import { expect, it } from "vitest";
import type { WebhookCopied } from "../../api/types/WebhookCopied.ts";
import type { WebhookLooseKey } from "../../api/types/WebhookLooseKey.ts";
import { looseSteps, newFields, senderAnswer } from "./copies.ts";

const loose = (table: string, field: string | null, isNew = true): WebhookLooseKey => ({
  step: 1,
  table: { fr: table },
  key: [{ fr: "Numéro" }],
  sender: field === null ? null : { names: { fr: field }, new: isNew },
});
const copied = (method: string, ...steps: WebhookLooseKey[]): WebhookCopied => ({
  method,
  module: "sales",
  module_names: { fr: "Ventes" },
  loose: steps,
});

it("tells the steps that the CRM cannot change from the others", () => {
  const { fixed, left } = looseSteps([
    copied("order.created", loose("Commandes", "Expéditeur")),
    copied("order.paid", loose("Commandes", null)),
    copied("client.changed"),
  ]);
  expect(fixed.map(({ method }) => method)).toEqual(["order.created"]);
  expect(left.map(({ method }) => method)).toEqual(["order.paid"]);
});

it("names each new field once", () => {
  const { fixed } = looseSteps([
    copied("order.created", loose("Commandes", "Expéditeur")),
    copied("order.paid", loose("Commandes", "Expéditeur"), loose("Clients", "Boutique", false)),
  ]);
  expect(newFields(fixed, ({ fr }) => fr!)).toEqual([{ table: "Commandes", field: "Expéditeur" }]);
});

it("only answers what is asked", () => {
  expect(senderAnswer([copied("order.created")], true)).toBeNull();
  expect(senderAnswer([copied("order.created", loose("Commandes", null))], false)).toBe(false);
});
