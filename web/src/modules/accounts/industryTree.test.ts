import { expect, test } from "vitest";
import type { Industry } from "../../api/types/Industry.ts";
import { industryOptions, parentOptions, pathName } from "./industryTree.ts";

function industry(id: string, parent_id: string | null, archived = false): Industry {
  const archived_at = archived ? "2026-12-28T00:00:00Z" : null;
  return { id, key: id, parent_id, labels: { fr: id }, position: 0, archived_at, used: false };
}
const all = [
  industry("Bar", "Restauration"),
  industry("Commerce", null),
  industry("Mines", null, true),
  industry("Charbon", "Mines"),
  industry("Restauration", "Commerce"),
  industry("Bâtiment", null),
];

test("industries are offered in the order of the tree, with their path", () => {
  const labels = (current?: string) => industryOptions(all, current).map(({ label }) => label);
  const active = [
    "Commerce",
    "Commerce › Restauration",
    "Commerce › Restauration › Bar",
    "Bâtiment",
  ];
  expect(labels()).toEqual(active);
  expect(labels("Bar")).toEqual(active);
  // Below an archived one: only for the account that has it.
  expect(labels("Charbon")).toEqual([...active, "Mines › Charbon"]);
  expect(pathName(all, "deleted")).toBe("");
});

test("an industry goes neither in itself nor below", () => {
  const values = parentOptions(all, all[4]).map(({ value }) => value);
  expect(values).toEqual(["Commerce", "Bâtiment"]);
  expect(parentOptions(all)).toHaveLength(4);
});
