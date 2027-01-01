import { expect, test } from "vitest";
import type { Field } from "../../api/types/Field.ts";
import { CREATED, type ListColumn, OWNER, shownOf } from "./columns.ts";

const property = (key: string, archived_at: string | null = null): ListColumn => ({
  key,
  label: key,
  field: { key, archived_at } as Field,
});
const ALL = [
  property("amount"),
  property("former", "2026-12-31T00:00:00Z"),
  { key: OWNER, label: "Responsable" },
  { key: CREATED, label: "Créée le" },
];
const shown = (chosen?: string[]) => shownOf(ALL, chosen).map(({ key }) => key);

test("a list shows all its columns until some are chosen", () => {
  expect(shown()).toEqual(["amount", OWNER, CREATED]);
  expect(shown([CREATED, "amount"])).toEqual([CREATED, "amount"]);
  expect(shown([])).toEqual([]);
});

test("a column that is archived or gone is left out", () => {
  expect(shown(["former", "gone", "amount"])).toEqual(["amount"]);
});
