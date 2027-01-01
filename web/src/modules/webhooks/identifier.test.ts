import { expect, test } from "vitest";
import type { WebhookContract } from "../../api/types/WebhookContract.ts";
import type { ContractShape } from "../../api/types/ContractShape.ts";
import {
  changedIn,
  choicesOf,
  draftsOf,
  expressionOf,
  fieldsOf,
  inputsOf,
  NONE,
  unfinished,
} from "./identifier.ts";

test("fields are written as an expression, and read again", () => {
  for (const [fields, expression] of [
    [[["numero"]], "$.numero"],
    [[["boutique"], ["client", "code"]], "[$.boutique, $.client.code]"],
    [[["n° de commande"], ['a"]b']], String.raw`[$["n° de commande"], $["a\"]b"]]`],
  ] as [string[][], string][]) {
    expect(expressionOf(fields)).toBe(expression);
    expect(fieldsOf(expression)).toEqual(fields);
  }
  expect(expressionOf([])).toBe("");
});

test("any other expression is left as it is", () => {
  for (const expression of ["", "$", "$.a + $.b", "[$.a]", "[$.a,$.b]", "$..a", "$.a[0]", "$.a, $.b", "[$.a, ]", '"C-1"']) {
    expect(fieldsOf(expression), expression).toBeNull();
  }
});

test("what was saved is found again, and what changes is told", () => {
  const saved = {
    created: { expression: "$.numero", shorten: false, personal: false },
    changed: { expression: "upper($.code)", shorten: true, personal: false },
  };
  const drafts = draftsOf(saved);
  expect(drafts["created"]!.way).toBe("fields");
  expect(drafts["changed"]!.way).toBe("expression");
  expect(changedIn(drafts, saved)).toEqual([]);

  // Another way that writes the same thing changes nothing.
  const same = { ...drafts, created: { ...drafts["created"]!, way: "expression" as const } };
  expect(changedIn(same, saved)).toEqual([]);
  const short = { ...drafts, created: { ...drafts["created"]!, shorten: true } };
  expect(changedIn(short, saved)).toEqual(["created"]);
  const none = { ...drafts, created: { ...drafts["created"]!, way: "none" as const } };
  expect(changedIn(none, saved)).toEqual(["created"]);
  expect(inputsOf(none)).toEqual({ changed: { expression: "upper($.code)", shorten: true } });

  expect(unfinished(none)).toBeNull();
  expect(unfinished({ ...none, other: { ...NONE, way: "fields" } })).toBe("other");
});

test("only a single value that is always there can be chosen", () => {
  const of = (...models: string[]): ContractShape => ({
    wraps: [],
    kinds: models.length ? ["object"] : ["text"],
    format: null,
    nullable: false,
    models,
  });
  const field = (key: string, shape = of()) => ({ key, required: false, documentation: null, shape });
  const model = (key: string, fields: ReturnType<typeof field>[], parts: string[] = []) => ({
    key,
    name: key,
    documentation: null,
    fields,
    parts,
    requires: [],
  });
  const contract: WebhookContract = {
    title: null,
    version: null,
    methods: [{ name: "created", documentation: null, body: of("Order") }],
    models: [
      model(
        "Order",
        [
          field("number"),
          field("client", of("Client")),
          field("lines", { ...of("Line"), wraps: ["list"] }),
        ],
        ["Dated"],
      ),
      model("Dated", [field("day")]),
      model("Client", [field("email"), field("lang"), field("sponsor", of("Client"))]),
      model("Line", [field("article")]),
    ],
    reserved: [],
  };
  const choices = choicesOf(contract, "created", { Client: ["email"] });
  expect(choices.map(({ names }) => names.join("."))).toEqual([
    "number",
    "client.email",
    "client.lang",
    "day",
  ]);
  expect(choices.filter(({ personal }) => personal).map(({ names }) => names.at(-1))).toEqual(["email"]);
  expect(choicesOf(contract, "created", { Client: [] }).filter(({ personal }) => personal)).toHaveLength(2);
  expect(choicesOf(contract, "other", {})).toEqual([]);
});
