import { describe, expect, it } from "vitest";
import type { ServiceField } from "../../api/types/ServiceField.ts";
import type { WidgetObject } from "../../api/types/WidgetObject.ts";
import {
  actionText,
  called,
  CREATE,
  isMissing,
  linksOf,
  modesOf,
  placesAt,
  sourceKey,
  sourcesOf,
  suits,
} from "./actions.ts";
import { type DraftAction, type DraftStep, newStep, newWay, type WorkflowDraft } from "./draft.ts";

const [TICKET, DELIVERY] = ["m_support:ticket", "m_support:delivery"];
const objects = [
  ["account", "compte"],
  ["contact", "contact"],
  [TICKET!, "ticket"],
  [DELIVERY!, "livraison"],
].map(([object, name]) => ({
  object,
  one: { fr: name },
  information: [{ key: "name", labels: { fr: "Nom" } }],
})) as unknown as WidgetObject[];

const field = (key: string, more: Partial<ServiceField> = {}): ServiceField => ({
  key,
  labels: { fr: key },
  type: "text",
  multiple: false,
  required: false,
  norm: null,
  list: null,
  choices: [],
  object: null,
  fields: [],
  ...more,
});

const create = (id: number, object: string, name?: string): DraftAction => ({
  id,
  key: `${object.replace("m_support:", "")}_${id}`,
  service: CREATE,
  context: { object },
  guard: null,
  values: name ? { name: { mode: "constant", value: name } } : {},
});

const step = (id: number, more: Partial<DraftStep>): DraftStep => ({
  ...newStep([]),
  id,
  labels: { fr: `Étape ${id}` },
  ...more,
});

/** 0 → 1 → 2, by a button then by an event. */
const draft: WorkflowDraft = {
  labels: { fr: "Installation" },
  multiple: false,
  starts: [{ id: 0, event: "contact.account_added", change: null, guard: null }],
  steps: [
    step(0, { ways: [newWay([], { by: "button", to: 1 })] }),
    step(1, {
      ways: [newWay([], { event: "ticket.closed", to: 2 })],
      actions: {
        enter: [create(0, DELIVERY!, "Livraison"), create(1, TICKET!), create(2, TICKET!)],
        exit: [create(3, TICKET!, "Bilan")],
      },
    }),
    step(2, {}),
  ],
};
const events = [
  { name: "contact.account_added", about: ["contact", "account"] },
  { name: "ticket.closed", about: [TICKET!, "account"] },
].map((event) => ({ ...event, object: {}, labels: {}, of: "" })) as never;
const relations = [{ key: "record.group", labels: { fr: "Groupe" }, object: "account" }];
const at = (place: number, moment: "enter" | "exit", rank: number) =>
  placesAt(
    draft,
    { step: draft.steps[place]!, moment, rank },
    "account",
    relations,
    events,
    objects,
  ).map(({ key }) => key);

describe("where the value of a field comes from", () => {
  it("only offers what is there when the action is done", () => {
    const own = ["record", "record.group"];
    expect(at(1, "enter", 0)).toEqual(own);
    expect(at(1, "enter", 2)).toEqual([...own, "made.delivery_0", "made.ticket_1"]);
    // Leaving comes after entering, and the event that has it leave is known.
    const entered = ["made.delivery_0", "made.ticket_1", "made.ticket_2"];
    expect(at(1, "exit", 0)).toEqual([...own, ...entered, `event.${TICKET}`]);
    expect(at(2, "enter", 0)).toEqual([...own, ...entered, "made.ticket_3", `event.${TICKET}`]);
    expect(at(0, "enter", 0)).toEqual([...own, "event.contact"]);
    expect(at(0, "exit", 0)).toEqual(own);
  });

  it("names each place", () => {
    const places = placesAt(
      draft,
      { step: draft.steps[1]!, moment: "enter", rank: 1 },
      "account",
      relations,
      events,
      objects,
    );
    expect(places.map(({ label }) => label)).toEqual([
      "Compte du workflow",
      "Compte · Groupe",
      "Action 1 · Livraison « Livraison »",
    ]);
  });

  it("offers records and fields of the right kind only", () => {
    const places = [
      { key: "record", object: "account", label: "Compte" },
      { key: "made.one", object: DELIVERY!, label: "Livraison" },
    ];
    const link = field("extended.delivery", { type: "record", object: DELIVERY! });
    expect(linksOf(link, places).map(({ key }) => key)).toEqual(["made.one"]);
    const fields = {
      account: [field("name"), field("extended.size", { type: "number" })],
      [DELIVERY!]: [field("extended.code")],
    };
    const sources = sourcesOf(field("name"), places, fields);
    expect(sources.map(({ key }) => key)).toEqual([
      "record.fields.name",
      "made.one.extended.code",
    ]);
    expect(modesOf(link, places, [], "empty")).toEqual(["empty", "link"]);
    expect(modesOf(field("name"), places, sources, "empty")).toEqual(["empty", "constant", "copy"]);
    expect(modesOf(field("due", { type: "date" }), [], [], "empty")).toEqual([
      "empty",
      "constant",
      "date",
    ]);
    // What was chosen before stays, for the server to say what is wrong.
    expect(modesOf(link, [], [], "link")).toEqual(["empty", "link"]);
    expect(suits(field("a", { multiple: true }), field("b"))).toBe(false);
    expect(sourceKey("record", "extended.size")).toBe("record.extended.size");
  });

  it("tells a required field that nothing fills in", () => {
    const required = field("folder", { required: true });
    expect(isMissing(required, undefined)).toBe(true);
    expect(isMissing(required, { mode: "constant", value: " " })).toBe(true);
    expect(isMissing(required, { mode: "copy", source: "record.fields.name" })).toBe(false);
    expect(isMissing(field("folder"), undefined)).toBe(false);
  });
});

it("tells what an action does", () => {
  expect(actionText(create(0, TICKET!, "Livrer la tireuse"), objects)).toBe(
    "Créer une fiche : Ticket « Livrer la tireuse »",
  );
  const fill = { ...create(0, "account"), ...called("crm:fill_field", "account") };
  expect(actionText({ ...fill, context: { object: "account", field: "name" } }, objects)).toBe(
    "Remplir « Nom »",
  );
  expect(fill.values).toEqual({ record: { mode: "link", source: "record" } });
});
