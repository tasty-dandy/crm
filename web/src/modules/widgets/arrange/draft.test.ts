import { expect, test } from "vitest";
import type { Section } from "../../../api/types/Section.ts";
import type { WidgetDetail } from "../../../api/types/WidgetDetail.ts";
import { type Draft, draftOf, inputOf, isChanged, withGuard } from "./draft.ts";

const place = (key: string, widget: string) => ({
  type: "widget" as const,
  key,
  widget,
  path: ["contacts"],
  size: "small" as const,
});
const SECTIONS: Section[] = [
  { key: "main", width: "full", arrangement: "top", content: [place("a", "people")] },
];
const DRAFT: Draft = { version: "l1", sections: SECTIONS, removed: [] };

test("what a module supplies and nobody placed is there from the start", () => {
  const names = { key: "account", names: { fr: "Fiche" }, object: "account" };
  const supplied = ["a", "b", "c"].map((key) => ({ key, names: { fr: key } }));
  const sections: Section[] = [
    {
      key: "main",
      width: "full",
      arrangement: "top",
      content: [{ type: "supplied", key: "a", size: "small" }],
    },
  ];
  const layout = { id: "1", version: "l1", sections, removed: ["b"] };
  const draft = draftOf(layout as never, { ...names, supplied } as never);
  expect(draft.sections.at(-1)?.content).toEqual([{ type: "supplied", key: "c", size: "small" }]);
  expect(isChanged(draft, draft)).toBe(false);
});

test("a link to a step or a tab that is gone is not sent", () => {
  const steps = [{ key: "one", labels: { fr: "Un" }, guard: "g" }];
  const rail = {
    key: "rail",
    definition: { steps: { type: "guards", in_order: true, steps } },
  } as unknown as WidgetDetail;
  const tabbed: Section = {
    key: "t",
    width: "full",
    arrangement: "tabs",
    tabs: [{ key: "first", labels: { fr: "Un" }, sections: [] }],
  };
  const linked = (tabs: Record<string, string>) => {
    const main = { ...SECTIONS[0]!, content: [{ ...place("a", "rail"), tabs }] };
    const draft = { ...DRAFT, sections: [main, tabbed] };
    const item = inputOf(draft, [rail]).sections[0]!.content![0]!;
    // What someone goes on arranging does not change.
    expect(draft.sections[0]!.content![0]).toMatchObject({ tabs });
    return "tabs" in item ? item.tabs : undefined;
  };
  expect(linked({ one: "first", gone: "first" })).toEqual({ one: "first" });
  expect(linked({ one: "gone" })).toBeUndefined();
});

test("a guard goes where it was asked for, and leaves", () => {
  const shown = withGuard(DRAFT, "a", "vip");
  expect(shown.sections[0]?.content?.[0]).toMatchObject({ guard: "vip" });
  expect(isChanged(shown, DRAFT)).toBe(true);
  expect(isChanged(withGuard(shown, "a", null), DRAFT)).toBe(false);
  // Someone removed the widget meanwhile.
  expect(withGuard(DRAFT, "gone", "vip")).toEqual(DRAFT);
});
