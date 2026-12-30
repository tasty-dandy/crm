/** What someone is arranging, before it is saved: the sections, and the widgets set meanwhile. */
import type { Labels } from "../../../api/types/Labels.ts";
import type { ArrangedScreen } from "../../../api/types/ArrangedScreen.ts";
import type { ScreenLayout } from "../../../api/types/ScreenLayout.ts";
import type { ScreenLayoutInput } from "../../../api/types/ScreenLayoutInput.ts";
import type { Section } from "../../../api/types/Section.ts";
import type { WidgetComponent } from "../../../api/types/WidgetComponent.ts";
import type { WidgetDefinition } from "../../../api/types/WidgetDefinition.ts";
import type { WidgetDetail } from "../../../api/types/WidgetDetail.ts";
import type { WidgetInformation } from "../../../api/types/WidgetInformation.ts";
import type { WidgetPlace } from "../../../api/types/WidgetPlace.ts";
import type { WidgetPlug } from "../../../api/types/WidgetPlug.ts";
import { keyFor } from "../../schemas/keys.ts";
import { each, edit, find, freeKey, placedIn, suppliedIn } from "./sections.ts";

export interface WidgetState {
  /** `null` for a new one: its key only holds until it is saved. */
  id: string | null;
  version: string;
  labels: Labels;
  component: string;
  object: string;
  definition: WidgetDefinition;
}

export interface Draft {
  version: string | null;
  sections: Section[];
  /** What the modules supply and nobody wants there. */
  removed: string[];
  /** Those that are new or were touched, by key. The others are as they are saved. */
  widgets: Record<string, WidgetState>;
}

/** With what the modules supply and nobody placed: it shows at the end of the screen. */
export function draftOf(layout: ScreenLayout, screen: ArrangedScreen): Draft {
  const placed = suppliedIn(layout.sections);
  const left = screen.supplied
    .map(({ key }) => key)
    .filter((key) => !placed.includes(key) && !layout.removed.includes(key));
  const { version, removed, sections } = layout;
  const more: Section[] = left.length
    ? [
        {
          key: freeKey(sections, "more"),
          width: "full",
          arrangement: "top",
          content: left.map((key) => ({ type: "supplied", key, size: "small" })),
        },
      ]
    : [];
  return { version, removed, sections: [...sections, ...more], widgets: {} };
}

const stateOf = ({ id, version, labels, component, object, definition }: WidgetDetail) => ({
  id,
  version,
  labels,
  component,
  object,
  definition,
});

export function widgetOf(draft: Draft, known: WidgetDetail[], key: string): WidgetState | null {
  const saved = known.find((widget) => widget.key === key);
  return draft.widgets[key] ?? (saved ? stateOf(saved) : null);
}

/** Not there when it is so, except this one: steps are in order unless told otherwise. */
const isLeftOut = (key: string, value: unknown) =>
  value === undefined || value === null || (value === false && key !== "in_order");

/** In the same order whatever they come from, and without what is empty. */
function ordered(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(ordered);
  if (typeof value !== "object" || value === null) return value;
  const entries = Object.entries(value)
    .filter(([key, one]) => !isLeftOut(key, one))
    .map(([key, one]) => [key, ordered(one)] as const)
    .filter(([, one]) => !(typeof one === "object" && one && Object.keys(one).length === 0));
  return Object.fromEntries(entries.toSorted(([a], [b]) => (a < b ? -1 : 1)));
}

export const same = (a: unknown, b: unknown) =>
  JSON.stringify(ordered(a)) === JSON.stringify(ordered(b));

const settings = ({ labels, component, object, definition }: WidgetState) => ({
  labels,
  component,
  object,
  definition,
});

/** Keys of the widgets to add or to change. */
export function touched(draft: Draft, known: WidgetDetail[]): string[] {
  return Object.keys(draft.widgets).filter((key) => {
    const saved = known.find((widget) => widget.key === key);
    return !saved || !same(settings(draft.widgets[key]!), settings(stateOf(saved)));
  });
}

export const isChanged = (draft: Draft, first: Draft, known: WidgetDetail[]) =>
  !same(draft.sections, first.sections) ||
  !same(draft.removed.toSorted(), first.removed.toSorted()) ||
  touched(draft, known).length > 0;

/** What to send, with the keys of the widgets in the order they are sent. */
export function inputOf(
  draft: Draft,
  known: WidgetDetail[],
  own: keyof Labels,
): { input: ScreenLayoutInput; keys: string[]; sections: Section[] } {
  const taken = known.map(({ key }) => key);
  const keys = touched(draft, known);
  // A new one takes the name that it has in the end, in English if there is one.
  const names = new Map<string, string>();
  for (const key of keys) {
    const { id, labels } = draft.widgets[key]!;
    if (id !== null) continue;
    const name = keyFor(labels.en?.trim() || labels[own] || "", [...taken, ...names.values()]);
    names.set(key, name);
  }
  const sections = structuredClone(draft.sections);
  const tabs = new Set<string>();
  each(sections, (key, { element }) => {
    if (element.type === "tab") tabs.add(key);
  });
  for (const placed of placedIn(sections)) {
    const steps = widgetOf(draft, known, placed.widget)?.definition.steps;
    // Of a step or of a tab that is gone since.
    const links = Object.entries(placed.tabs ?? {}).filter(
      ([step, tab]) =>
        tabs.has(tab) &&
        (steps?.type === "choice" ||
          (steps?.type === "guards" && steps.steps.some(({ key }) => key === step))),
    );
    delete placed.tabs;
    if (links.length > 0) placed.tabs = Object.fromEntries(links);
    placed.widget = names.get(placed.widget) ?? placed.widget;
  }
  const widgets = keys.map((key) => {
    const state = draft.widgets[key]!;
    const { id, version } = state;
    return id === null
      ? { type: "new" as const, widget: { ...settings(state), key: names.get(key)! } }
      : { type: "changed" as const, id, version, widget: settings(state) };
  });
  const { version, removed } = draft;
  return { input: { version, sections, removed, widgets }, keys, sections };
}

/** Key of a widget until it is saved. */
export function newWidgetKey(draft: Draft, known: WidgetDetail[]): string {
  for (let n = 1; ; n++) {
    const key = `new_${n}`;
    if (!draft.widgets[key] && !known.some((widget) => widget.key === key)) return key;
  }
}

const NUMBERS = ["sum", "average"] as const;

/** Whether an information goes in a place. */
export const suits = (place: WidgetPlace, { kind }: WidgetInformation) =>
  place.accepts.some((one) => one.type === "information" && one.kind === kind);

export const accepts = (place: WidgetPlace, type: "calculation" | "text") =>
  place.accepts.some((one) => one.type === type);

/** Whether it only means something for a single record. */
export const needsOne = ({ reading, places }: WidgetComponent) =>
  reading === "steps" ||
  (reading === "one" && !places.some((place) => accepts(place, "calculation")));

/** The same for a widget that is set. */
export const showsOne = ({ definition }: WidgetState, component: WidgetComponent) =>
  needsOne(component) ||
  (component.reading === "one" &&
    Object.values(definition.places ?? {}).flat().some(({ type }) => type === "information"));

/** Without the new widgets that nobody finished, once they are placed nowhere. */
export function withoutUnfinished(
  draft: Draft,
  components: WidgetComponent[],
  own: keyof Labels,
): Draft {
  const placed = placedIn(draft.sections).map(({ widget }) => widget);
  const kept = Object.entries(draft.widgets).filter(([key, widget]) => {
    const component = components.find((one) => one.key === widget.component);
    const complete =
      component && Object.keys(problemsOf(widget, component, own)).length === 0;
    return widget.id !== null || placed.includes(key) || complete;
  });
  return { ...draft, widgets: Object.fromEntries(kept) };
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

/** Texts, numbers and dates have an order that people expect. The same on the server. */
export const sortable = ({ kind, several, archived }: WidgetInformation) =>
  !several && !archived && ["text", "number", "date"].includes(kind);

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
  const { guard, sort, limit, opens, steps } = definition;
  return {
    ...(guard && { guard }),
    ...(many && sort && { sort }),
    ...(many && limit && { limit }),
    ...(to.opens && opens && { opens }),
    ...(to.reading === "steps" && {
      steps: steps ?? { type: "guards" as const, in_order: true, steps: [] },
    }),
    places: Object.fromEntries(places),
  };
}

/** About other records: nothing of what it read is there any more. */
export const emptied = ({ limit, opens }: WidgetDefinition): WidgetDefinition => ({
  ...(limit && { limit }),
  ...(opens && { opens }),
});

export const isEmptied = (definition: WidgetDefinition) =>
  same(definition, emptied(definition));

export const MIN_STEPS = 2;
export const MAX_STEPS = 10;

export type Problem = "title" | "place" | "steps" | "step" | "text";

/** What is missing in a widget, by path on the server. */
export function problemsOf(
  { labels, definition }: WidgetState,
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
  return problems;
}

/** Where a guard goes: of a widget, of what is placed or a tab, or of a step. */
export type GuardPlace = { type: "widget" } | { type: "element" } | { type: "step"; step: string };

export function withGuard(
  draft: Draft,
  known: WidgetDetail[],
  key: string,
  place: GuardPlace,
  guard: string | null,
): Draft {
  if (place.type === "element") {
    const sections = edit(draft.sections, key, (element) => {
      const holder =
        element.type === "tab" ? element.tab : element.type === "widget" ? element.placed : null;
      if (!holder) return;
      delete holder.guard;
      if (guard) holder.guard = guard;
    });
    return { ...draft, sections };
  }
  const found = find(draft.sections, key)?.element;
  if (found?.type !== "widget") return draft;
  return withWidget(draft, known, found.placed.widget, (widget) => {
    const { definition } = widget;
    if (place.type === "widget") {
      const { guard: _, ...rest } = definition;
      return { ...widget, definition: { ...rest, ...(guard && { guard }) } };
    }
    const { steps } = definition;
    if (steps?.type !== "guards") return widget;
    const next = steps.steps.map((step) =>
      step.key === place.step ? { ...step, guard: guard ?? "" } : step,
    );
    return { ...widget, definition: { ...definition, steps: { ...steps, steps: next } } };
  });
}

export function withWidget(
  draft: Draft,
  known: WidgetDetail[],
  key: string,
  change: (widget: WidgetState) => WidgetState,
): Draft {
  const widget = widgetOf(draft, known, key);
  if (!widget) return draft;
  return { ...draft, widgets: { ...draft.widgets, [key]: change(widget) } };
}
