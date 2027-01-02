import { beforeAll, expect, test } from "vitest";
import type { Field } from "../../api/types/Field.ts";
import type { FieldSource } from "../../api/types/FieldSource.ts";
import type { WidgetInformation } from "../../api/types/WidgetInformation.ts";
import type { WidgetObject } from "../../api/types/WidgetObject.ts";
import type { WorkflowDefinition } from "../../api/types/WorkflowDefinition.ts";
import { load } from "../../i18n/index.ts";
import { hearersOf, targetOf } from "./effect.ts";
import { askedAtFirst, isAsking, modesFor } from "./given.ts";
import { newPress } from "./pressId.ts";
import { insertablesOn } from "./sources.ts";

beforeAll(() => load("fr-FR", "fr-FR"));

const field = (key: string, more: Partial<Field>) =>
  ({ key, type: "text", multiple: false, required: false, ...more }) as Field;

test("people are asked at first for what the event cannot do without", () => {
  const values = askedAtFirst([field("day", { required: true }), field("note", {})]);
  expect(values).toEqual({ day: { mode: "ask" } });
  expect(isAsking(values)).toBe(true);
  expect(isAsking({ note: { mode: "constant", value: "x" } })).toBe(false);
  expect(isAsking(undefined)).toBe(false);
});

test("a field is only given what suits it", () => {
  const sources = [{ key: "record.fields.name", suits: ["note"] }] as FieldSource[];
  expect(modesFor(field("note", {}), sources, "empty")).toEqual([
    "empty",
    "ask",
    "constant",
    "copy",
    "text",
  ]);
  const day = field("day", { type: "date", required: true });
  expect(modesFor(day, sources, "ask")).toEqual(["ask", "constant"]);
  // What was set stays there, to be changed.
  expect(modesFor(day, sources, "copy")).toContain("copy");
  expect(modesFor(field("site", { type: "link" }), sources, "ask")).toEqual(["empty", "ask"]);
});

test("one tells what hears the event, and where", () => {
  const event = {
    module: "installation",
    key: "asked",
    heard_by: [
      { object: "workflow", id: "w1", labels: { fr: "Installation" } },
      { object: "workflow", id: "w2", labels: { fr: "Contrôle" } },
    ],
  };
  expect(targetOf(event)).toBe("m_installation.event:asked");
  const definition = {
    multiple: false,
    starts: [{ event: "event.asked", guard: null }],
    steps: [
      { key: "a", labels: { fr: "Prévue" }, transitions: [{ event: "event.asked" }] },
      { key: "b", labels: { fr: "Faite" }, transitions: [{ event: "event.other" }] },
    ],
  } as unknown as WorkflowDefinition;
  expect(hearersOf(event, [{ id: "w1", definition }])).toEqual([
    "Workflow « Installation » : démarrage et étape « Prévue »",
    "Workflow « Contrôle »",
  ]);
});

test("each press has an id of its own, that the server can read", () => {
  const ids = Array.from({ length: 50 }, newPress);
  expect(new Set(ids).size).toBe(50);
  for (const id of ids) {
    expect(id).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
  }
});

test("a text can show what the record says, and what it leads to", () => {
  const information = (key: string, more: Partial<WidgetInformation> = {}): WidgetInformation => ({
    key,
    labels: { fr: key },
    kind: "text",
    several: false,
    archived: false,
    ...more,
  });
  const objects = [
    {
      object: "deal",
      one: { fr: "affaire" },
      information: [
        information("name"),
        information("extended.day", { kind: "date" }),
        information("extended.gone", { archived: true }),
        information("extended.lines", { kind: "rows" }),
        information("address.city"),
      ],
      relations: [
        { key: "parent", labels: { fr: "Compte" }, to: "account", many: false, archived: false },
        { key: "tasks", labels: { fr: "Tâches" }, to: "task", many: true, archived: false },
      ],
    },
    { object: "account", one: { fr: "compte" }, information: [information("name")], relations: [] },
  ] as unknown as WidgetObject[];
  expect(insertablesOn(objects, "deal").map(({ key, type }) => [key, type])).toEqual([
    ["record.fields.name", "text"],
    ["record.extended.day", "date"],
    ["record.parent.fields.name", "text"],
  ]);
  expect(insertablesOn(objects, "unknown")).toEqual([]);
});
