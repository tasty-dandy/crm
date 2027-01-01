import { describe, expect, test } from "vitest";
import type { WebhookContract } from "../../api/types/WebhookContract.ts";
import type { ContractField } from "../../api/types/ContractField.ts";
import type { ContractModel } from "../../api/types/ContractModel.ts";
import type { ContractShape } from "../../api/types/ContractShape.ts";
import { carried, markField, markModel, sameMarks, sectionsOf, sharedWith } from "./structure.ts";

const shape = (more: Partial<ContractShape> = {}): ContractShape => ({
  wraps: [],
  kinds: ["text"],
  format: null,
  nullable: false,
  models: [],
  ...more,
});
const of = (...models: string[]) => shape({ kinds: ["object"], models });
const field = (key: string, its = shape(), required = false): ContractField => ({
  key,
  required,
  documentation: null,
  shape: its,
});
const model = (key: string, fields: ContractField[], more: Partial<ContractModel> = {}) => ({
  key,
  name: key,
  documentation: null,
  fields,
  parts: [],
  requires: [],
  ...more,
});

const shop: WebhookContract = {
  title: null,
    version: null,
  reserved: [],
  methods: [
    { name: "ordered", documentation: null, body: of("Order") },
    { name: "changed", documentation: null, body: of("Client") },
    { name: "ping", documentation: null, body: null },
  ],
  models: [
    model("Order", [
      field("number", shape(), true),
      field("client", of("Client"), true),
      field("payer", of("Client")),
      field("lines", shape({ kinds: ["object"], wraps: ["list"], models: ["Line"] })),
    ]),
    model("Client", [field("name"), field("sponsor", of("Client")), field("address", of("Address"))]),
    model("Line", [field("item")]),
    model("Address", [field("city")]),
  ],
};
const lines = (contract: WebhookContract, method: string) =>
  sectionsOf(contract, method).flatMap(({ model, path, rows }) => [
    `${model.key} @ ${path}`,
    ...rows.map((row) => `${row.path}${row.required ? "!" : ""}${row.same.map((one) => ` = ${one}`).join("")}`),
  ]);

describe("the structure of a message", () => {
  test("tells each model once, where it is first met", () => {
    expect(lines(shop, "ordered")).toEqual([
      "Order @ ",
      "number!",
      "payer = Client",
      "Client @ client",
      "client.name",
      "client.sponsor = Client",
      "Address @ client.address",
      "client.address.city",
      "Line @ lines[ ]",
      "lines[ ].item",
    ]);
    const [, client, , line] = sectionsOf(shop, "ordered");
    expect([client!.required, client!.list, line!.required, line!.list]).toEqual([true, false, false, true]);
    expect(sectionsOf(shop, "ping")).toEqual([]);
  });

  test("tells what a model takes from others, and what can be one or another", () => {
    const contract: WebhookContract = {
      ...shop,
      methods: [{ name: "sent", documentation: null, body: shape({ kinds: ["object"], wraps: ["list"], models: ["Big"] }) }],
      models: [
        model("Big", [field("who", shape({ kinds: ["text", "object"], models: ["Person", "Firm"] }))], {
          parts: ["Base"],
          requires: ["id"],
        }),
        model("Base", [field("id")]),
        model("Person", [field("name")], { parts: ["Base"] }),
        model("Firm", [field("vat")]),
      ],
    };
    expect(lines(contract, "sent")).toEqual([
      "Big @ [ ]",
      "[ ].who",
      "Base @ [ ]",
      "[ ].id!",
      "Person @ [ ].who",
      "[ ].who.name",
      "Firm @ [ ].who",
      "[ ].who.vat",
    ]);
    const sections = sectionsOf(contract, "sent");
    expect(sections.map(({ choice }) => choice)).toEqual([false, false, true, true]);
    expect(sections[2]!.also).toEqual(["Base"]);
  });

  test("ends for a model that leads to thousands of others", () => {
    const count = 20_000;
    const chain = Array.from({ length: count }, (_, rank) =>
      model(`M${rank}`, [field("next", of(`M${(rank + 1) % count}`))]),
    );
    const contract = { ...shop, methods: [{ name: "a", documentation: null, body: of("M0") }], models: chain };
    expect(sectionsOf(contract, "a")).toHaveLength(count);
  });

  test("tells where else a model is", () => {
    const shared = sharedWith(shop, "ordered");
    expect(shared.get("Client")).toEqual(["changed"]);
    expect(shared.has("Order")).toBe(false);
  });
});

describe("what is about people", () => {
  test("a property marks its model, which keeps its mark without any", () => {
    const marked = markField({}, "Client", "name", true);
    expect(marked).toEqual({ Client: ["name"] });
    expect(markField(marked, "Client", "name", false)).toEqual({ Client: [] });
    expect(markModel(marked, "Client", false)).toEqual({});
    expect(markModel({}, "Client", true)).toEqual({ Client: [] });
    expect(sameMarks({ A: ["x", "y"], B: [] }, { B: [], A: ["y", "x"] })).toBe(true);
    expect(sameMarks({ A: [] }, {})).toBe(false);
  });

  test("another contract keeps what it still has", () => {
    const marks = { Client: ["name", "age"], "#/components/schemas/Gone": ["x"], Order: [] };
    expect(carried(shop, ["ordered", "old"], marks)).toEqual({
      exposed: ["ordered"],
      marks: { Client: ["name"], Order: [] },
      lost: ["old", "Client.age", "Gone"],
    });
  });

  test("a mark whose properties are all gone does not grow to the whole model", () => {
    const { marks, lost } = carried(shop, [], { Client: ["age"] });
    expect(marks).toEqual({});
    expect(lost).toEqual(["Client.age"]);
  });
});
