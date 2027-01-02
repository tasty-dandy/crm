/** What someone is arranging, before it is saved. */
import type { ArrangedScreen } from "../../../api/types/ArrangedScreen.ts";
import type { ScreenLayout } from "../../../api/types/ScreenLayout.ts";
import type { ScreenLayoutInput } from "../../../api/types/ScreenLayoutInput.ts";
import type { Section } from "../../../api/types/Section.ts";
import type { WidgetChange } from "../../../api/types/WidgetChange.ts";
import type { WidgetDetail } from "../../../api/types/WidgetDetail.ts";
import {
  type GuardPlace,
  same,
  type Settings,
  settingsOf,
  withGuard as guarded,
} from "../definition.ts";
import { each, edit, find, freeKey, placedIn, suppliedIn } from "./sections.ts";

export interface Draft {
  version: string | null;
  sections: Section[];
  /** What the modules supply and nobody wants there. */
  removed: string[];
  /** The widgets that have other settings than those that are saved, by key. */
  widgets?: Record<string, ChangedWidget>;
}

interface ChangedWidget extends Settings {
  /** Of the widget that was changed: someone else may save another one meanwhile. */
  version: string;
}

/** The widgets, as they are in the draft. */
export const drafted = (widgets: WidgetDetail[], { widgets: changed = {} }: Draft) =>
  widgets.map((widget) => ({ ...widget, ...changed[widget.key] }));

/** Changes what a widget is and shows. `saved`: all of them, as they are on the server. */
export function withWidget(
  draft: Draft,
  saved: WidgetDetail[],
  key: string,
  settings: Settings,
): Draft {
  const widget = saved.find((one) => one.key === key);
  if (!widget) return draft;
  const { [key]: before, ...others } = draft.widgets ?? {};
  // Back to what it was: nothing is left to save.
  if (same(settings, settingsOf(widget))) return { ...draft, widgets: others };
  const version = before?.version ?? widget.version;
  return { ...draft, widgets: { ...others, [key]: { ...settingsOf(settings), version } } };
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
  return { version, removed, sections: [...sections, ...more] };
}

export const isChanged = (draft: Draft, first: Draft) =>
  !same(draft.sections, first.sections) ||
  !same(draft.removed.toSorted(), first.removed.toSorted()) ||
  Object.keys(draft.widgets ?? {}).length > 0;

/** Without the widgets that were saved as they are. `saved`: all of them, as they are now. */
export function withoutSaved(now: Draft, sent: Draft, saved: WidgetDetail[]): Draft {
  const { widgets, ...draft } = now;
  const left = Object.entries(widgets ?? {}).flatMap(([key, widget]) => {
    if (same(widget, sent.widgets?.[key])) return [];
    // Changed again since: from what was just saved.
    const version = saved.find((one) => one.key === key)?.version ?? widget.version;
    return [[key, { ...widget, version }] as const];
  });
  return left.length > 0 ? { ...draft, widgets: Object.fromEntries(left) } : draft;
}

/** The keys of the widgets to send, in this order. One that left the page is not changed. */
export const changedIn = ({ sections, widgets = {} }: Draft) => {
  const there = new Set(placedIn(sections).map(({ widget }) => widget));
  return Object.keys(widgets).filter((key) => there.has(key));
};

/** What to send. `widgets`: as they are in the draft. */
export function inputOf(draft: Draft, widgets: WidgetDetail[]): ScreenLayoutInput {
  const { version, removed } = draft;
  const sections = structuredClone(draft.sections);
  const tabs = new Set<string>();
  each(sections, (key, { element }) => {
    if (element.type === "tab") tabs.add(key);
  });
  for (const placed of placedIn(sections)) {
    const steps = widgets.find(({ key }) => key === placed.widget)?.definition.steps;
    // Of a step or of a tab that is gone since.
    const links = Object.entries(placed.tabs ?? {}).filter(
      ([step, tab]) =>
        tabs.has(tab) &&
        (steps?.type === "choice" ||
          (steps?.type === "guards" && steps.steps.some(({ key }) => key === step))),
    );
    delete placed.tabs;
    if (links.length > 0) placed.tabs = Object.fromEntries(links);
  }
  const changes = changedIn(draft).flatMap((key): WidgetChange[] => {
    const { version, ...widget } = draft.widgets![key]!;
    const id = widgets.find((one) => one.key === key)?.id;
    return id === undefined ? [] : [{ type: "changed", id, version, widget }];
  });
  return { version, sections, removed, ...(changes.length > 0 && { widgets: changes }) };
}

/** The guard that shows a tab, a widget where it is placed, or what a module supplies. */
export function withGuard(draft: Draft, key: string, guard: string | null): Draft {
  const sections = edit(draft.sections, key, (element) => {
    const holder =
      element.type === "tab"
        ? element.tab
        : element.type === "widget"
          ? element.placed
          : element.type === "supplied"
            ? element.supplied
            : null;
    if (!holder) return;
    delete holder.guard;
    if (guard) holder.guard = guard;
  });
  return { ...draft, sections };
}

/** The same for a guard of what the widget placed there shows, wherever it is placed. */
export function withWidgetGuard(
  draft: Draft,
  saved: WidgetDetail[],
  key: string,
  place: GuardPlace,
  guard: string | null,
): Draft {
  const element = find(draft.sections, key)?.element;
  if (element?.type !== "widget") return draft;
  const { widget } = element.placed;
  const settings = drafted(saved, draft).find((one) => one.key === widget);
  return settings ? withWidget(draft, saved, widget, guarded(settings, place, guard)) : draft;
}
