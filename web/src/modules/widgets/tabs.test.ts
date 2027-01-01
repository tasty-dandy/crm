import { expect, test } from "vitest";
import type { SectionView } from "../../api/types/SectionView.ts";
import type { TabView } from "../../api/types/TabView.ts";
import { openTab, withTab } from "./tabs.ts";

const section = (key: string, tabs: TabView[], content: SectionView[] = []): SectionView => ({
  key,
  labels: null,
  width: "full",
  arrangement: tabs.length ? "tabs" : "top",
  content: content.map((one) => ({ type: "section", ...one })),
  tabs,
});
const tab = (key: string, ...sections: SectionView[]): TabView => ({ key, labels: {}, sections });

const inner = section("inner", [tab("cities"), tab("people")]);
const outer = [tab("general"), tab("group", section("around", [], [inner])), tab("history")];
const other = [tab("numbers"), tab("texts")];
const page = [section("outer", outer), section("other", other)];

test("the first tab is open, unless another one is asked for", () => {
  expect(openTab(outer, [])?.key).toBe("general");
  expect(openTab(outer, ["history"])?.key).toBe("history");
  // Hidden or unknown.
  expect(openTab(outer, ["gone"])?.key).toBe("general");
  // Inside another one, which then opens too.
  expect(openTab(outer, ["people"])?.key).toBe("group");
  expect(openTab([], ["people"])).toBeUndefined();
});

test("a tab opens with those around it, in place of those next to it", () => {
  expect(withTab(page, [], "history")).toEqual(["history"]);
  expect(withTab(page, ["history"], "people")).toEqual(["group", "people"]);
  expect(withTab(page, ["group", "people"], "cities")).toEqual(["group", "cities"]);
  // Those of another section stay, not those that are gone.
  expect(withTab(page, ["texts", "gone", "group"], "general")).toEqual(["general", "texts"]);
});
