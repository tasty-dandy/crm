import { expect, it } from "vitest";
import type { Automation } from "../../../api/types/Automation.ts";
import { definitionOf, draftOf, placeOf, withGuard } from "./draft.ts";
import { newBox } from "./graph.ts";
import { t } from "../../../i18n/index.ts";
import { boxText, detailText, type Names, placesFor, startTexts, wayText } from "./words.ts";
import { waysPart } from "./parts.ts";

const box = {
  ...newBox([], {
    service: "crm:create_record",
    context: { object: "m_support.ticket" },
    values: {
      name: { mode: "constant" as const, value: "Appeler" },
      note: { mode: "cases" as const, cases: [{ guard: "", text: [] }], otherwise: [] },
    },
  }),
  failed: { to: "box_1", limit: { max: 3, exit: "end" as const } },
};
const definition: Automation["definition"] = {
  starts: [{ event: "account.created", guard: "client" }],
  boxes: [box],
};
const names = {
  boxes: [box],
  offers: [],
  sendable: [{ target: "m_support.event:asked", labels: { fr: "Demande" }, module: { fr: "Support" } }],
  startable: [{ target: "m_support.automation:tell", labels: { fr: "Prévenir" }, object: "account" }],
  modules: [],
  objects: [{ object: "m_support.ticket", one: { fr: "ticket" }, information: [] }],
} as unknown as Names;

it("sends what it was given", () => {
  const draft = draftOf({ labels: {}, definition, places: {} });
  expect(definitionOf(draft)).toEqual(definition);
});

it("puts the guard that was just made where it was asked", () => {
  const draft = draftOf({ labels: {}, definition, places: {} });
  expect(withGuard(draft, { start: 0 }, "other").starts[0]!.guard).toBe("other");
  const cases = withGuard(draft, { box: "box_1", field: "note", rank: 0 }, "client");
  expect(cases.boxes[0]!.values.note).toMatchObject({ cases: [{ guard: "client" }] });
});

it("finds the box and the arrow that the server refuses", () => {
  expect(placeOf("definition.boxes[0].failed.limit.max", [box])).toEqual({ box: "box_1", outcome: "failed" });
  expect(placeOf("definition.boxes[0].values.name", [box])).toEqual({ box: "box_1", outcome: null });
  expect(placeOf("definition.boxes[4]", [box])).toBeNull();
  expect(placeOf("labels.fr", [box])).toBeNull();
});

it("tells what it does", () => {
  expect(boxText(names, "box_1")).toBe("1. Créer une fiche");
  expect(detailText(names, box)).toBe("Ticket « Appeler »");
  const sent = (event: string) => ({
    ...box,
    service: "crm:send_event",
    context: { object: "account", event },
  });
  expect(detailText(names, sent("m_support.event:asked"))).toBe("Demande");
  // One that is not there any more is still told.
  expect(detailText(names, sent("m_support.event:gone"))).toBe("m_support.event:gone");
  const launches = (automation: string) => ({ ...box, service: "crm:start_automation", context: { automation } });
  expect(detailText(names, launches("m_support.automation:tell"))).toBe("Prévenir");
  const waits = (value: number, unit: string) => {
    const fixed = (one: number | string) => ({ mode: "constant" as const, value: one });
    return { ...box, service: "crm:wait", context: {}, values: { amount: fixed(value), unit: fixed(unit) } };
  };
  expect(detailText(names, waits(1, "hours"))).toBe("1 heure");
  expect(detailText(names, waits(3, "days"))).toBe("3 jours");
  expect(wayText(names, "started", null)).toBe("Dès le départ : Rien");
  expect(wayText(names, "failed", box.failed)).toBe(
    "En erreur, 3 fois au plus : 1. Créer une fiche. Ensuite : Fin",
  );
  const known = { events: [], guards: [{ key: "client", labels: { fr: "Client" } }], values: {} as never };
  const { starts } = draftOf({ labels: {}, definition, places: {} });
  expect(startTexts(known, starts)).toEqual(["Quand : account.created", "Si « Client »"]);
  expect(startTexts(known, [])).toEqual(["Lancé par un workflow ou un automatisme", ""]);
});

it("asks how many times, and what comes next, for what goes back", () => {
  const part = waysPart(names, box, "at", false);
  expect(part.properties.map(({ key }) => key)).toEqual([
    "at.started",
    "at.succeeded",
    "at.failed",
    "at.failed.limit.max",
    "at.failed.limit.exit",
  ]);
  expect(part.changed("at.failed.limit.max", 5)![0]!.failed!.limit!.max).toBe(5);
  // No whole number: it is still to choose.
  expect(part.changed("at.failed.limit.max", 1.5)![0]!.failed!.limit!.max).toBeNull();
  expect(part.changed("at.failed", "·")![0]!.failed).toBeNull();
  expect(part.changed("at.other", "x")).toBeNull();
});

it("knows who sent the event of the company that starts it, and what it says", () => {
  const event = {
    name: "event.asked",
    of: "m_support.event",
    labels: { fr: "Demande" },
    about: [],
    fields: [{ key: "extended.day", type: "date" }],
  } as never;
  const follows = { contact: "record.extended.main_account" };
  const start = { event: "event.asked", guard: null, follows };
  const { starts } = draftOf({ labels: {}, definition: { starts: [start], boxes: [box] }, places: {} });
  expect(definitionOf({ labels: {}, starts, boxes: [box], places: {} }).starts).toEqual([start]);
  const places = placesFor(names, box, "account", [], starts, [event]);
  const sent = places.filter(({ key }) => /^(origin|started)/.test(key));
  expect(sent.map(({ key }) => key)).toEqual(["origin.contact", "started.asked"]);
  expect(sent[1]).toMatchObject({
    label: t.workflows.origins.click("Demande"),
    fields: [{ key: "extended.day" }],
  });
  // Any other event tells nothing more.
  expect(placesFor(names, box, "account", [], starts.map((one) => ({ ...one, event: "account.created" })), [event])).not.toContainEqual(
    expect.objectContaining({ key: "origin.contact" }),
  );
});
