import { expect, test } from "vitest";
import type { TransactionReview } from "../../api/types/TransactionReview.ts";
import type { TransactionShown } from "../../api/types/TransactionShown.ts";
import type { ContractShape } from "../../api/types/ContractShape.ts";
import { linesOf, sameVersioning, statesOf, versioningInput, versioningOf } from "./versions.ts";

const shape = (kind: "text" | "number"): ContractShape => ({
  wraps: [],
  kinds: [kind],
  format: null,
  nullable: false,
  models: [],
});

test("what goes away is told first", () => {
  const lines = linesOf({
    same: false,
    more: false,
    added: ["commande.expediee"],
    removed: ["commande.annulee"],
    fields: [
      { field: "date", methods: ["commande.creee"], change: "optional" },
      { field: "client.courriel", methods: ["commande.creee"], change: "added", required: false },
      { field: "total", methods: [], change: "type", before: shape("number"), after: shape("text") },
      { field: "client.email", methods: ["commande.creee"], change: "removed" },
    ],
  });
  expect(lines.map(({ look, name }) => `${look} ${name}`)).toEqual([
    "removed commande.annulee",
    "removed client.email",
    "added commande.expediee",
    "added client.courriel",
    "changed date",
    "changed total",
  ]);
  expect(lines.at(-1)!.about).toMatch(/nombre.+texte/);
});

test("the transactions of a version are counted by state", () => {
  const made = (id: string, version: string) =>
    ({ id, service_id: "shop", contract_version: version }) as TransactionShown;
  const all = [made("a", "v1"), made("b", "v2"), made("c", "v2"), made("d", "v2")];
  const reviews = [
    { id: "b", state: "review" },
    { id: "c", state: "ready" },
  ] as TransactionReview[];
  expect(statesOf("shop", "v1", all, reviews)).toEqual([["ready", 1]]);
  expect(statesOf("shop", "v2", all, reviews)).toEqual([
    ["ready", 2],
    ["review", 1],
  ]);
  expect(statesOf("other", "v2", all, reviews)).toEqual([]);
});

test("a name without a place to read it is not sent", () => {
  const none = versioningOf();
  expect(versioningInput({ ...none, name: "X-Version" })).toEqual({
    version_source: null,
    version_name: null,
    unknown_version: "error",
  });
  expect(sameVersioning(none, { ...none, name: "X-Version" })).toBe(true);
  expect(sameVersioning(none, { ...none, source: "header", name: "X-Version" })).toBe(false);
});
