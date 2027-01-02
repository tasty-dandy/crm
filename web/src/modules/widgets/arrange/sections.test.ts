import { expect, test } from "vitest";
import type { Section } from "../../../api/types/Section.ts";
import type { SectionItem } from "../../../api/types/SectionItem.ts";
import {
  addTab,
  arrange,
  canGo,
  each,
  elementAt,
  find,
  insert,
  inside,
  move,
  nudge,
  placesFor,
  remove,
} from "./sections.ts";

const widget = (key: string): SectionItem => ({
  type: "widget",
  key,
  widget: key,
  path: [],
  size: "small",
});
const section = (key: string, content: SectionItem[] = []): Section => ({
  key,
  width: "full",
  arrangement: "top",
  content,
});
const inner = (one: Section): SectionItem => ({ type: "section", ...one });
const tabbed = (key: string, tabs: Record<string, Section[]>): Section => ({
  key,
  width: "full",
  arrangement: "tabs",
  tabs: Object.entries(tabs).map(([name, sections]) => ({
    key: name,
    labels: { fr: name },
    sections,
  })),
});

/** Each element in what holds it: `a(b c)`. */
function told(sections: Section[]): string {
  const of = (within: string | null): string => {
    const own: string[] = [];
    each(sections, (key, found) => {
      if (found.within === within) own.push(key + (of(key) && `(${of(key)})`));
    });
    return own.join(" ");
  };
  return of(null);
}

const screen = () => [
  section("a", [widget("one"), inner(section("in", [widget("two")])), widget("three")]),
  tabbed("t", { left: [section("l", [widget("four")])], right: [section("r")] }),
];
const START = "a(one in(two) three) t(left(l(four)) right(r))";

test("an element is found with what is around", () => {
  expect(told(screen())).toBe(START);
  expect(find(screen(), "two")).toMatchObject({ within: "in", index: 0, around: ["a", "in"] });
  expect(find(screen(), "l")).toMatchObject({ within: "left", level: 2, around: ["t", "left"] });
  expect(find(screen(), "nothing")).toBeNull();
});

test("a section takes all it holds, and never goes in itself", () => {
  const before = screen();
  expect(told(move(before, "a", "right", 0))).toBe(
    "t(left(l(four)) right(a(one in(two) three) r))",
  );
  expect(told(before)).toBe(START);
  expect(canGo(before, "a", "a")).toBe(false);
  expect(canGo(before, "a", "in")).toBe(false);
  expect(told(move(before, "a", "in", 0))).toBe(START);
  // What was in a section is in the screen as the others are.
  expect(move(before, "in", null, 0)[0]).not.toHaveProperty("type");
  expect(find(move(before, "l", "a", 0), "l")!.element).toMatchObject({
    section: { type: "section" },
  });
});

test("four levels, and not one more", () => {
  const deep = [
    section("1", [inner(section("2", [inner(section("3", [inner(section("4"))]))]))]),
    section("x"),
  ];
  expect(canGo(deep, "x", "3")).toBe(true);
  expect(canGo(deep, "x", "4")).toBe(false);
  expect(canGo(deep, "2", "x")).toBe(true);
  expect(canGo(deep, "1", "x")).toBe(false);
  expect(arrange(deep, "1", "tabs", {})).not.toBeNull();
  // Widgets need one more section, in the tab.
  expect(arrange(insert(deep, "4", find(screen(), "one")!.element), "4", "tabs", {})).toBeNull();
});

test("widgets only go in sections that hold some", () => {
  expect(placesFor(screen(), "one")).toEqual(["a", "in", "l", "r"]);
  expect(placesFor(screen(), "r")).toEqual([null, "a", "in", "left", "l", "right"]);
});

test("up and down, from one section to the next", () => {
  const steps = (key: string, by: 1 | -1) => {
    const seen: string[] = [];
    for (let now = nudge(screen(), key, by); now && seen.length < 20; now = nudge(now, key, by)) {
      const { within, index } = find(now, key)!;
      seen.push(`${within} ${index}`);
    }
    return seen;
  };
  expect(steps("two", 1)).toEqual(["a 2", "a 3", "l 0", "l 1", "r 0"]);
  expect(steps("four", -1)).toEqual(["in 1", "in 0", "a 1", "a 0"]);
  expect(steps("t", -1)).toEqual(["null 0"]);
  // Out of the one around, beside it.
  expect(steps("in", 1)).toEqual(["a 2", "null 1", "null 2"]);
  expect(told(nudge(screen(), "right", -1)!)).toBe(
    "a(one in(two) three) t(right(r) left(l(four)))",
  );
  expect(nudge(screen(), "left", -1)).toBeNull();
});

test("a section in tabs keeps its content, and gives it back", () => {
  const tabs = arrange(screen(), "a", "tabs", { fr: "Un" })!;
  expect(told(tabs)).toBe(
    "a(tab(section(one in(two) three))) t(left(l(four)) right(r))",
  );
  expect(told(arrange(tabs, "a", "left", {})!)).toBe(
    "a(section(one in(two) three)) t(left(l(four)) right(r))",
  );
  // Tabs one after the other, in their order.
  expect(told(arrange(screen(), "t", "top", {})!)).toBe("a(one in(two) three) t(l(four) r)");
  expect(told(arrange([section("e")], "e", "tabs", {})!)).toBe("e(tab)");
  const more = addTab(screen(), "t", { key: "new", labels: {}, sections: [] });
  expect(find(more, "new")).toMatchObject({ index: 2, count: 3 });
});

test("what leaves with an element", () => {
  const names = (key: string) =>
    inside(screen(), key).map((one) => (one.type === "widget" ? one.placed.key : ""));
  expect(names("a")).toEqual(["one", "two", "three"]);
  expect(names("left")).toEqual(["four"]);
  expect(told(remove(screen(), "in"))).toBe("a(one three) t(left(l(four)) right(r))");
  expect(told(remove(screen(), "left"))).toBe("a(one in(two) three) t(right(r))");
});

test("where the server refuses something", () => {
  expect(elementAt(screen(), "sections[0].content[1].content[0].path")).toEqual({
    key: "two",
    field: "path",
  });
  expect(elementAt(screen(), "sections[1].tabs[0].labels.fr")).toEqual({
    key: "left",
    field: "labels.fr",
  });
  expect(elementAt(screen(), "elsewhere.sections[0]")).toBeNull();
});

test("a list of records goes from a section to another, like a widget", () => {
  const list = { type: "list" as const, key: "list", object: "m_sales:deal" };
  const page = insert([section("a"), section("b", [widget("w")])], "a", { type: "list", list });
  expect(told(page)).toBe("a(list) b(w)");
  expect(inside(page, "a").map((element) => element.type)).toEqual(["list"]);
  expect(move(page, "list", "b", 0)[1]!.content![0]).toEqual(list);
  expect(canGo(page, "list", null)).toBe(false);
});

test("a link goes where a widget goes, and holds nothing", () => {
  const link: SectionItem = { type: "link", key: "to_deals", page: "m_sales:page:deals" };
  const page = insert([section("a"), section("b", [widget("w")])], "a", { type: "link", link });
  expect(inside(page, "a").map((element) => element.type)).toEqual(["link"]);
  expect(find(page, "to_deals")?.within).toBe("a");
  expect(canGo(page, "to_deals", "b")).toBe(true);
  expect(canGo(page, "w", "to_deals")).toBe(false);
  expect(find(remove(page, "to_deals"), "to_deals")).toBeNull();
});
