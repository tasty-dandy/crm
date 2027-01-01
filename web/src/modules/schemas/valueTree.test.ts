import { expect, test } from "vitest";
import type { ListValueDetail } from "../../api/types/ListValueDetail.ts";
import {
  isKeyWithdrawn,
  isWithdrawn,
  keyOptions,
  parentOptions,
  pathName,
  valueOptions,
  withdrawnBranch,
} from "./valueTree.ts";

function industry(id: string, parent_id: string | null, archived = false): ListValueDetail {
  const archived_at = archived ? "2026-12-28T00:00:00Z" : null;
  const labels = { fr: id };
  const gone = { archived_at, archived_by: null };
  return { id, key: `key_${id}`, parent_id, labels, position: 0, ...gone, actions: [] };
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
  // Below a withdrawn one: only for the account that has it.
  expect(labels("Charbon")).toEqual([...active, "Mines › Charbon"]);
  expect(pathName(all, "deleted")).toBe("");
});

test("what is below a withdrawn one is withdrawn too", () => {
  const gone = all.filter(({ id }) => isWithdrawn(all, id)).map(({ id }) => id);
  expect(gone).toEqual(["Mines", "Charbon"]);
  expect(withdrawnBranch(all).map(({ id }) => id)).toEqual(gone);
  expect(isKeyWithdrawn(all, "key_Charbon")).toBe(true);
  expect(isKeyWithdrawn(all, "key_Bar")).toBe(false);
  // Erased by a former version of the program: the record still has it.
  expect(isKeyWithdrawn(all, "erased")).toBe(true);
});

test("the present value is shown but not offered once it is withdrawn", () => {
  const charbon = { value: "key_Charbon", label: "Mines › Charbon", withdrawn: true };
  expect(keyOptions(all, "key_Charbon").at(-1)).toEqual(charbon);
  expect(keyOptions(all, "key_Bar").some(({ withdrawn }) => withdrawn)).toBe(false);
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
