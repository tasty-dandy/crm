import { expect, test } from "vitest";
import type { ListValueDetail } from "../../api/types/ListValueDetail.ts";
import { keyOptions, valueOptions, parentOptions, pathName } from "./valueTree.ts";

function industry(id: string, parent_id: string | null, archived = false): ListValueDetail {
  const archived_at = archived ? "2026-12-28T00:00:00Z" : null;
  return { id, key: `key_${id}`, parent_id, labels: { fr: id }, position: 0, archived_at, used: false };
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
  const labels = (current?: string) => valueOptions(all, current).map(({ label }) => label);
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

test("a record gets the key of what is chosen", () => {
  expect(keyOptions(all, "").slice(0, 2)).toEqual([
    { value: "key_Commerce", label: "Commerce" },
    { value: "key_Restauration", label: "Commerce › Restauration" },
  ]);
  const offered = (current: string) => keyOptions(all, current).map(({ value }) => value);
  expect(offered("")).not.toContain("key_Charbon");
  expect(offered("key_Charbon")).toContain("key_Charbon");
});

test("an industry goes neither in itself nor below", () => {
  const values = parentOptions(all, all[4]).map(({ value }) => value);
  expect(values).toEqual(["Commerce", "Bâtiment"]);
  expect(parentOptions(all)).toHaveLength(4);
});
