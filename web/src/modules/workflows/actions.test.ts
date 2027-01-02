import { describe, expect, it } from "vitest";
import type { ServiceField } from "../../api/types/ServiceField.ts";
import type { ServiceOffer } from "../../api/types/ServiceOffer.ts";
import type { WidgetObject } from "../../api/types/WidgetObject.ts";
import {
  actionText,
  called,
  CREATE,
  insertablesOf,
  isOutside,
  isRust,
  isMissing,
  madeText,
  linksOf,
  modesOf,
  maybeNobody,
  placesAt,
  readsPerson,
  resultPlace,
  sourceKey,
  sourcesOf,
  suits,
  countedBy,
  firstFill,
  withGuardIn,
} from "./actions.ts";
import { type DraftAction, type DraftStep, newCase, newEvent, newStep, type WorkflowDraft } from "./draft.ts";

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
  file: null,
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

const timed = (id: number, amount: number, unit: "minute" | "day"): DraftAction => ({
  ...create(id, TICKET!),
  after: { amount, unit },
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
  places: {},
  starts: [{ id: 0, event: "contact.account_added", change: null, guard: null, follows: {} }],
  steps: [
    step(0, { events: [newEvent([], { by: "button", cases: [newCase([], { to: 1 })] })] }),
    step(1, {
      events: [newEvent([], { event: "ticket.closed", cases: [newCase([], { to: 2 })] })],
      actions: {
        enter: [create(0, DELIVERY!, "Livraison"), create(1, TICKET!), create(2, TICKET!)],
        // Added in another order than that of time.
        during: [timed(5, 3, "day"), timed(4, 90, "minute")],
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
const at = (place: number, moment: "enter" | "during" | "exit", rank: number) =>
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
    // Time has it done, and no event: it knows those that come before it.
    expect(at(1, "during", 0)).toEqual([...own, ...entered]);
    expect(at(1, "during", 1)).toEqual([...own, ...entered, "made.ticket_4"]);
    const later = [...entered, "made.ticket_4", "made.ticket_5"];
    expect(at(1, "exit", 0)).toEqual([...own, ...later, `event.${TICKET}`]);
    expect(at(2, "enter", 0)).toEqual([...own, ...later, "made.ticket_3", `event.${TICKET}`]);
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
    expect(modesOf(field("name"), places, sources, "empty")).toEqual([
      "empty",
      "constant",
      "text",
      "cases",
      "copy",
    ]);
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

describe("a text with holes", () => {
  const places = [
    { key: "record", object: "account", label: "Compte du workflow" },
    { key: "made.one", object: TICKET!, label: "Action 1 · Ticket" },
  ];
  const fields = {
    account: [field("name"), field("extended.site", { type: "record" }), field("visit", { type: "date" })],
    [TICKET!]: [field("extended.folder")],
  };

  it("shows the fields of the records, and the step", () => {
    const all = insertablesOf(places, fields, "enter", objects);
    expect(all.map(({ key, group, label }) => [key, `${group} · ${label}`])).toEqual([
      ["record.fields.name", "Compte · name"],
      ["record.fields.visit", "Compte · visit"],
      ["made.one.extended.folder", "Action 1 · Ticket · extended.folder"],
      ["step.name", "L'étape · Nom de l'étape"],
      ["step.entered", "L'étape · Date d'entrée"],
    ]);
    const left = insertablesOf(places, fields, "exit", objects).at(-1);
    expect(left?.key).toBe("step.left");
  });

  it("only goes in a text that is alone", () => {
    const modes = (more: Partial<ServiceField>) => modesOf(field("x", more), [], [], "empty");
    expect(modes({})).toContain("text");
    expect(modes({ multiple: true })).not.toContain("text");
    expect(modes({ type: "date" })).not.toContain("cases");
  });

  it("is missing as soon as one case of a required field has none", () => {
    const required = field("name", { required: true });
    const text = [{ text: "Livrer" }];
    expect(isMissing(required, { mode: "text", text: [] })).toBe(true);
    expect(isMissing(required, { mode: "text", text })).toBe(false);
    const cases = [{ guard: "client", text }];
    expect(isMissing(required, { mode: "cases", cases, otherwise: [] })).toBe(true);
    expect(isMissing(required, { mode: "cases", cases, otherwise: text })).toBe(false);
  });

  it("names a record by what is always the same", () => {
    const hole = { source: "record.fields.name", look: "as_is" as const, otherwise: null };
    const action = create(0, TICKET!);
    action.values.name = { mode: "text", text: [{ text: "Livrer " }, { hole }] };
    expect(madeText(action, objects)).toBe("Ticket « Livrer … »");
  });
});

it("calls an outside service on no record", () => {
  const sms = "m_postal:send_sms";
  expect(called(sms, "account")).toEqual({ service: sms, context: {}, values: {} });
  expect([sms, CREATE, "crm:fill_field"].map(isOutside)).toEqual([true, false, false]);
});

it("sends an event from the record that follows the workflow", () => {
  const target = "m_follow_up.event:installation_done";
  const send = { ...create(0, "account"), ...called("crm:send_event", "account") };
  expect(send.context).toEqual({ object: "account" });
  expect(send.values).toEqual({ record: { mode: "link", source: "record" } });
  expect(actionText(send, objects)).toBe("Déclencher « À choisir »");
  const chosen = { ...send, context: { object: "account", event: target } };
  const names = { [target]: { fr: "Installation terminée" } };
  expect(actionText(chosen, objects, names)).toBe("Déclencher « Installation terminée »");
});

describe("whoever makes the passage", () => {
  const person = [field("id", { type: "member" }), field("team_id", { type: "team" }), field("name")];
  const places = placesAt(
    draft,
    { step: draft.steps[1]!, moment: "enter", rank: 0 },
    "account",
    relations,
    events,
    objects,
    person,
  );

  it("goes where a person, a team or a text does", () => {
    const keys = (more: Partial<ServiceField>) =>
      sourcesOf(field("x", more), places, {}).map(({ key }) => key);
    expect(keys({ type: "member" })).toContain("person.fields.id");
    expect(keys({ type: "date" })).toEqual([]);
    expect(places.at(-1)?.label).toBe("La personne qui fait le passage");
    const holes = insertablesOf(places, {}, "enter", objects).map(({ key }) => key);
    expect(holes).toContain("person.fields.name");
  });

  it("warns when nobody may be there", () => {
    expect(readsPerson({ user: { mode: "copy", source: "person.fields.id" } })).toBe(true);
    const hole = { source: "person.fields.name", look: "as_is" as const, otherwise: null };
    expect(readsPerson({ name: { mode: "text", text: [{ hole }] } })).toBe(true);
    expect(readsPerson({ name: { mode: "copy", source: "record.fields.name" } })).toBe(false);
    const [first, second] = [newStep([]), { ...newStep([]), id: 1 }];
    const pressed = { ...newEvent([], { by: "button" }), cases: [{ ...newCase([]), to: 1 }] };
    const only = { ...draft, starts: [], steps: [{ ...first, events: [pressed] }, second] };
    expect(maybeNobody(only, second, "enter")).toBe(false);
    const late = { amount: 3, unit: "day" as const, to: 1 };
    const timely = { ...only, steps: [{ ...first, events: [pressed], expiration: late }, second] };
    expect(maybeNobody(timely, second, "enter")).toBe(true);
    expect(maybeNobody(timely, timely.steps[0]!, "exit")).toBe(true);
  });
});

describe("someone of a team", () => {
  const person = field("assigned_user_id", { type: "member" });
  it("is offered where a record names a person", () => {
    expect(modesOf(person, [], [], "empty", true)).toEqual(["empty", "team"]);
    expect(modesOf(person, [], [], "empty")).toEqual(["empty"]);
    expect(modesOf(field("name"), [], [], "empty", true)).not.toContain("team");
    const first = firstFill("team", [], [], "sales");
    expect(first).toEqual({ mode: "team", team: "sales", way: "turn", guard: null, most: null, otherwise: null });
  });
  it("is counted on the field that it goes to", () => {
    const context = { object: "account", field: "extended.seller" };
    expect(countedBy({ service: "crm:create_record", context: { object: "account" } }, "extended.seller")).toEqual(context);
    expect(countedBy({ service: "crm:fill_field", context }, "value")).toEqual(context);
    expect(countedBy({ service: "crm:assign_owner", context: { object: "account" } }, "user")?.field).toBe(
      "assigned_user_id",
    );
    expect(countedBy({ service: "m_support:call", context: {} }, "person")).toBeNull();
  });
  it("receives the guard that was made for what counts", () => {
    const fill = firstFill("team", [], [], "sales")!;
    expect(withGuardIn(fill, 0, "running")).toEqual({ ...fill, guard: "running" });
    const cases = { mode: "cases" as const, cases: [{ guard: "", text: [] }], otherwise: [] };
    expect(withGuardIn(cases, 0, "running")).toEqual({ ...cases, cases: [{ guard: "running", text: [] }] });
    expect(withGuardIn(undefined, 0, "running")).toBeNull();
  });
});

it("lets what a service in Rust gives be used by what comes after it", () => {
  const PRICE = "m_support.rust:price";
  expect([isRust(PRICE), isOutside(PRICE)]).toEqual([true, false]);
  const offer = {
    name: PRICE,
    labels: { fr: "Calculer un prix" },
    results: [field("total", { labels: { fr: "Prix total" }, type: "number" })],
  } as unknown as ServiceOffer;
  const price: DraftAction = { ...create(1, "account"), key: "price", service: PRICE };
  const given = resultPlace(price, [offer], (name) => `${name}, avant`);
  expect(given).toMatchObject({ key: "result.price", label: "Calculer un prix, avant" });
  expect(resultPlace(create(2, "account"), [offer], String)).toBeNull();
});
