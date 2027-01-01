import { expect, test } from "vitest";
import type { WebhookContract } from "../../api/types/WebhookContract.ts";
import type { ContractField } from "../../api/types/ContractField.ts";
import { proposalsFor, type Readable, readableOf } from "./proposals.ts";

const field = (key: string, more: Partial<ContractField["shape"]> = {}): ContractField => ({
  key,
  required: false,
  documentation: null,
  shape: { wraps: [], kinds: ["text"], format: null, nullable: false, models: [], ...more },
});
const model = (key: string, fields: ContractField[]) => ({
  key,
  name: key,
  documentation: null,
  fields,
  parts: [],
  requires: [],
});
const CONTRACT: WebhookContract = {
  title: null,
    version: null,
  reserved: [],
  methods: [
    {
      name: "commande.creee",
      documentation: null,
      body: { wraps: [], kinds: ["object"], format: null, nullable: false, models: ["Commande"] },
    },
  ],
  models: [
    model("Commande", [
      field("numero"),
      field("n° client"),
      field("client", { kinds: ["object"], models: ["Client"] }),
      field("lignes", { wraps: ["list"], kinds: ["object"], models: ["Ligne"] }),
    ]),
    model("Client", [field("nom"), field("parrain", { kinds: ["object"], models: ["Client"] })]),
    model("Ligne", [field("article"), field("quantite")]),
  ],
};
const READABLE: Readable[] = [
  { name: "event", fields: () => readableOf(CONTRACT, "commande.creee") },
  { name: "step_1", fields: () => [{ name: "id" }] },
];
const FUNCTIONS = [{ name: "warn(value, condition, message)", insert: "warn(" }, { name: "isemail(text)", insert: "isemail(" }];
const FIELDS = [{ name: "number", about: "Numéro" }];

/** What is proposed where `|` is, as it would be written. */
function at(script: string) {
  const cursor = script.indexOf("|");
  const code = script.replace("|", "");
  const found = proposalsFor(code, cursor, READABLE, FIELDS, FUNCTIONS);
  return found && found.options.map(({ insert }) => code.slice(0, found.from) + insert);
}

test("the message and the steps before are proposed", () => {
  expect(at('{ "number": $.| }')).toEqual(['{ "number": $.event', '{ "number": $.step_1']);
  expect(at("$.step_1.|")).toEqual(["$.step_1.id"]);
  expect(at("$.event.nu|")).toEqual([
    "$.event.numero",
    '$.event["n° client"]',
    "$.event.client",
    "$.event.lignes",
  ]);
  // An object that contains itself is followed as far as someone goes.
  expect(at("$.event.client.parrain.parrain.|")).toContain("$.event.client.parrain.parrain.nom");
});

test("what has no name to propose proposes nothing", () => {
  expect(at("$.event.lignes.|")).toBeNull();
  expect(at("$.ghost.|")).toBeNull();
  expect(at('{ "number": "$.|" }')).toBeNull();
  expect(at('{ "number": 12| }')).toBeNull();
});

test("inside a loop, each line is what is read", () => {
  const loop = (inside: string) => `[ { "$source": $.event.lignes, "article": ${inside} } ]`;
  expect(at(loop("$.|"))?.map((text) => text.slice(text.lastIndexOf("$")))).toEqual(["$.article", "$.quantite"]);
  expect(at('[ { "$source": $.| } ]')).toContain('[ { "$source": $.event');
  // Even before it is closed.
  expect(at('[ { "$source": $.event.lignes, "article": $.|')).toHaveLength(2);
  expect(at("$.event.lignes[0].|")).toEqual(["$.event.lignes[0].article", "$.event.lignes[0].quantite"]);
});

test("the fields to fill in are proposed as names", () => {
  expect(at('{ "|')).toEqual(['{ "number": ']);
  expect(at('{ "name": $.event.numero, "|": 1 }')).toEqual(['{ "name": $.event.numero, "number']);
  expect(at('{ "name": "|" }')).toBeNull();
  expect(at('{ "extra": { "|" } }')).toBeNull();
});

test("who asks sees where to start", () => {
  const found = at('{ "number": | }')!;
  expect(found.slice(0, 2)).toEqual(['{ "number": $.event', '{ "number": $.step_1']);
  // Then what can be called.
  expect(found.slice(2)).toEqual(['{ "number": warn(', '{ "number": isemail(']);
});

test("the functions that check are proposed where a value can begin", () => {
  expect(at('{ "a": wa| }')).toEqual(['{ "a": warn(']);
  expect(at('{ "a": warn($.a, ise|')).toEqual(['{ "a": warn($.a, isemail(']);
  // Neither in a text, nor for the name of something that is read.
  expect(at('{ "a": "wa|" }')).toBeNull();
  expect(at("$.event.wa|")).toEqual(expect.not.arrayContaining(["warn("]));
  expect(at('{ "a": other| }')).toBeNull();
});
