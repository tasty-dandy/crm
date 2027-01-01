import { expect, test } from "vitest";
import type { SectionView } from "../../api/types/SectionView.ts";
import { groupsOf, nextSort } from "./reports.ts";

const report = (key: string) => ({ type: "widget", key });
const section = (key: string, more: object) =>
  ({ type: "section", key, labels: null, content: [], tabs: [], ...more }) as unknown as SectionView;

test("the reports are together under the closest name", () => {
  const sections = [
    section("a", { content: [report("one"), section("b", { content: [report("two")] })] }),
    section("c", {
      labels: { fr: "Ventes" },
      content: [section("d", { content: [report("three")] })],
      tabs: [{ key: "t", labels: { fr: "Onglet" }, sections: [section("e", { content: [report("four")] })] }],
    }),
    section("empty", { labels: { fr: "Vide" } }),
  ];
  const told = groupsOf(sections).map(({ labels, reports }) => [
    labels?.fr,
    reports.map(({ key }) => key).join(),
  ]);
  expect(told).toEqual([
    [undefined, "one"],
    [undefined, "two"],
    ["Ventes", "three"],
    ["Onglet", "four"],
  ]);
});

test("a title sorts, then the other way round", () => {
  const up = { information: "name", descending: false };
  const down = { information: "name", descending: true };
  expect(nextSort("name", null)).toBe("name");
  expect(nextSort("name", up)).toBe("-name");
  expect(nextSort("name", down)).toBe("name");
  expect(nextSort("city", up)).toBe("city");
});
