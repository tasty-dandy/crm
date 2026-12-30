/** What someone is arranging, before it is saved. */
import type { ArrangedScreen } from "../../../api/types/ArrangedScreen.ts";
import type { ScreenLayout } from "../../../api/types/ScreenLayout.ts";
import type { ScreenLayoutInput } from "../../../api/types/ScreenLayoutInput.ts";
import type { Section } from "../../../api/types/Section.ts";
import type { WidgetDetail } from "../../../api/types/WidgetDetail.ts";
import { same } from "../definition.ts";
import { each, edit, freeKey, placedIn, suppliedIn } from "./sections.ts";

export interface Draft {
  version: string | null;
  sections: Section[];
  /** What the modules supply and nobody wants there. */
  removed: string[];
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
  !same(draft.removed.toSorted(), first.removed.toSorted());

/** What to send. */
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
  return { version, sections, removed };
}

/** The guard that shows a tab, or a widget where it is placed. */
export function withGuard(draft: Draft, key: string, guard: string | null): Draft {
  const sections = edit(draft.sections, key, (element) => {
    const holder =
      element.type === "tab" ? element.tab : element.type === "widget" ? element.placed : null;
    if (!holder) return;
    delete holder.guard;
    if (guard) holder.guard = guard;
  });
  return { ...draft, sections };
}
