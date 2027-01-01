/** What a widget is, before it is saved or placed: its form, its object, and what it shows. */
import type { InformationKind } from "../../api/types/InformationKind.ts";
import type { Labels } from "../../api/types/Labels.ts";
import type { TextPart } from "../../api/types/TextPart.ts";
import type { WidgetButton } from "../../api/types/WidgetButton.ts";
import type { WidgetComponent } from "../../api/types/WidgetComponent.ts";
import type { WidgetDefinition } from "../../api/types/WidgetDefinition.ts";
import type { WidgetInformation } from "../../api/types/WidgetInformation.ts";
import type { WidgetInput } from "../../api/types/WidgetInput.ts";
import type { WidgetPlace } from "../../api/types/WidgetPlace.ts";
import type { WidgetPlug } from "../../api/types/WidgetPlug.ts";
import { t } from "../../i18n/index.ts";
import { isOwnTarget } from "../schemas/keys.ts";
import type { Node } from "./tree/paths.ts";

export type Settings = Omit<WidgetInput, "key">;

export const settingsOf = ({ labels, component, object, definition }: Settings): Settings => ({
  labels,
  component,
  object,
  definition,
});

const isLeftOut = (key: string, value: unknown) =>
  value === undefined || value === null || (value === false && key !== "in_order");

/** In the same order whatever they come from, and without what is empty. */
function ordered(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(ordered);
  if (typeof value !== "object" || value === null) return value;
  const entries = Object.entries(value)
    .filter(([key, one]) => !isLeftOut(key, one))
    .map(([key, one]) => [key, ordered(one)] as const)
    .filter(
      // A button to add is there even before it has a text.
      ([key, one]) =>
        key === "adds" || !(typeof one === "object" && one && Object.keys(one).length === 0),
    );
  return Object.fromEntries(entries.toSorted(([a], [b]) => (a < b ? -1 : 1)));
}

export const same = (a: unknown, b: unknown) =>
  JSON.stringify(ordered(a)) === JSON.stringify(ordered(b));

const NUMBERS = ["sum", "average"] as const;

/** Whether an information goes in a place. */
export const suits = (place: WidgetPlace, { kind }: WidgetInformation) =>
  place.accepts.some((one) => one.type === "information" && one.kind === kind);

export const accepts = (place: WidgetPlace, type: "calculation" | "text") =>
  place.accepts.some((one) => one.type === type);

/** Whether a button can make one more of its records. The same on the server. */
export const canAdd = ({ reading }: WidgetComponent, object: string) =>
  reading === "many" && isOwnTarget(object);

/** Whether it only means something for a single record. */
export const needsOne = ({ reading, places }: WidgetComponent) =>
  reading === "steps" ||
  reading === "button" ||
  (reading === "one" && !places.some((place) => accepts(place, "calculation")));

/** The same for a widget that is set. */
export const showsOne = ({ definition }: Pick<Settings, "definition">, component: WidgetComponent) =>
  needsOne(component) ||
  (component.reading === "one" &&
    Object.values(definition.places ?? {}).flat().some(({ type }) => type === "information"));

/**
 * The ways that lead to what a widget shows, the best first: the shortest, but to several records
 * for one that lists or counts them. `nodes`: all that can be reached, the shortest ways first.
 */
export function waysFor(
  widget: Pick<Settings, "object" | "definition">,
  component: WidgetComponent,
  nodes: Node[],
): Node[] {
  const one = showsOne(widget, component);
  const ways = nodes.filter(({ object, many }) => object === widget.object && !(one && many));
  return one ? ways : ways.toSorted((a, b) => Number(b.many) - Number(a.many));
}

/** What can go in a place, written as a choice of a list. `many`: there are several records. */
export function plugsFor(
  place: WidgetPlace,
  information: WidgetInformation[],
  { reading }: WidgetComponent,
  many: boolean,
) {
  const ofRecord = information.filter(
    (one) => suits(place, one) && !(reading === "one" && many),
  );
  const numbers = accepts(place, "calculation")
    ? information.filter(({ kind, several }) => kind === "number" && !several)
    : [];
  return {
    information: ofRecord,
    counts: accepts(place, "calculation"),
    totals: numbers.flatMap((of) => NUMBERS.map((calculation) => ({ calculation, of }))),
    text: accepts(place, "text"),
  };
}

export const codeOf = (plug: WidgetPlug): string =>
  plug.type === "information"
    ? `information ${plug.key}`
    : plug.type === "text"
      ? "text"
      : `${plug.calculation}${plug.of ? ` ${plug.of}` : ""}`;

export function plugOf(code: string): WidgetPlug {
  const [kind, key] = code.split(" ") as [string, string | undefined];
  if (kind === "text") return { type: "text", labels: {} };
  if (kind === "information") return { type: "information", key: key! };
  const calculation = kind as "count" | "sum" | "average";
  return { type: "calculation", calculation, ...(key && { of: key }) };
}

/** What has a single value has an order. The same on the server. */
export const sortable = ({ kind, several, archived }: WidgetInformation) =>
  !several && !archived && kind !== "rows";

/** Both directions, in words, for a kind of information. */
export function ordersOf(kind: InformationKind | undefined): readonly string[] {
  const { orders } = t.arrange;
  if (kind === "number" || kind === "date" || kind === "boolean") return orders[kind];
  return kind === "choice" || kind === "list" ? orders.listed : orders.text;
}

/**
 * The settings that go on meaning something in another component: the places in common. `several`:
 * its path leads to several records.
 */
export function reshaped(
  definition: WidgetDefinition,
  to: WidgetComponent,
  information: WidgetInformation[],
  several: boolean,
): WidgetDefinition {
  const many = to.reading === "many";
  const fits = (place: WidgetPlace) => (plug: WidgetPlug) =>
    plug.type === "information"
      ? !(to.reading === "one" && several) &&
        information.some((one) => one.key === plug.key && suits(place, one))
      : accepts(place, plug.type);
  const places = to.places.flatMap((place) => {
    const kept = (definition.places?.[place.key] ?? []).filter(fits(place)).slice(0, place.most);
    return kept.length > 0 ? [[place.key, kept] as const] : [];
  });
  const { guard, sort, limit, opens, adds, steps, button } = definition;
  // It has a guard of its own, that tells why it waits.
  if (to.reading === "button") return { button: button ?? { event: "" } };
  return {
    ...(guard && { guard }),
    ...(many && sort && { sort }),
    ...(many && limit && { limit }),
    ...(to.opens && opens && { opens }),
    ...(many && adds && { adds }),
    ...(to.reading === "steps" && {
      steps: steps ?? { type: "guards" as const, in_order: true, steps: [] },
    }),
    places: Object.fromEntries(places),
  };
}

/** About other records: nothing of what it read is there any more. */
export const emptied = ({ limit, opens, button }: WidgetDefinition): WidgetDefinition => ({
  ...(limit && { limit }),
  ...(opens && { opens }),
  ...(button && { button: emptiedButton(button) }),
});

/** What it says and gives without reading anything of the record. */
function emptiedButton(given: WidgetButton): WidgetButton {
  const { guard: _guard, otherwise: _otherwise, ...button } = given;
  const isTyped = (text: TextPart[]) => text.every((part) => "text" in part);
  const values = Object.entries(button.values ?? {}).filter(
    ([, given]) => given.mode !== "copy" && (given.mode !== "text" || isTyped(given.text)),
  );
  const { question = [] } = button;
  return {
    ...button,
    ...(button.values && { values: Object.fromEntries(values) }),
    ...(button.question && { question: isTyped(question) ? question : [] }),
  };
}

export const isEmptied = (definition: WidgetDefinition) =>
  same(definition, emptied(definition));

export const MIN_STEPS = 2;
export const MAX_STEPS = 10;

export type Problem = "title" | "event" | "place" | "steps" | "step" | "text";

/** What to say of it, next to its property. */
export const problemText = (path: string, problem: Problem) =>
  problem === "place" && path === "definition.places.title"
    ? t.arrange.titleNeeded
    : t.arrange.problems[problem];

/** What is missing in a widget, by path on the server. */
export function problemsOf(
  { labels, definition }: Pick<Settings, "labels" | "definition">,
  component: WidgetComponent,
  own: keyof Labels,
): Record<string, Problem> {
  const problems: Record<string, Problem> = {};
  if (!labels[own]?.trim()) problems[`labels.${own}`] = "title";
  for (const place of component.places) {
    const plugs = definition.places?.[place.key] ?? [];
    if (plugs.length < place.least) problems[`definition.places.${place.key}`] = "place";
    plugs.forEach((plug, index) => {
      if (plug.type === "text" && !plug.labels[own]?.trim()) {
        problems[`definition.places.${place.key}[${index}].labels.${own}`] = "text";
      }
    });
  }
  if (definition.adds && !definition.adds.labels[own]?.trim()) {
    problems[`definition.adds.labels.${own}`] = "text";
  }
  if (component.reading === "steps") {
    const { steps } = definition;
    if (!steps) problems["definition.steps"] = "steps";
    else if (steps.type === "guards") {
      if (steps.steps.length < MIN_STEPS) problems["definition.steps"] = "steps";
      steps.steps.forEach(({ labels: names, guard }, index) => {
        const path = `definition.steps.steps[${index}]`;
        if (!names[own]?.trim()) problems[`${path}.labels.${own}`] = "text";
        if (!guard) problems[`${path}.guard`] = "step";
      });
    }
  }
  if (component.reading === "button") {
    const { event, guard, otherwise } = definition.button ?? { event: "" };
    if (!event) problems["definition.button.event"] = "event";
    if (guard && !otherwise?.[own]?.trim()) {
      problems[`definition.button.otherwise.${own}`] = "text";
    }
  }
  return problems;
}

/** Where a guard goes: of the widget, of its button, or of one of its steps. */
export type GuardPlace = { type: "widget" } | { type: "button" } | { type: "step"; step: string };

export function withGuard(widget: Settings, place: GuardPlace, guard: string | null): Settings {
  const { definition } = widget;
  if (place.type === "widget") {
    const { guard: _, ...rest } = definition;
    return { ...widget, definition: { ...rest, ...(guard && { guard }) } };
  }
  const { steps, button } = definition;
  if (place.type === "button") {
    if (!button) return widget;
    const { guard: _, otherwise, ...rest } = button;
    const next = guard ? { ...rest, guard, otherwise: otherwise ?? {} } : rest;
    return { ...widget, definition: { ...definition, button: next } };
  }
  if (steps?.type !== "guards") return widget;
  const next = steps.steps.map((step) =>
    step.key === place.step ? { ...step, guard: guard ?? "" } : step,
  );
  return { ...widget, definition: { ...definition, steps: { ...steps, steps: next } } };
}
