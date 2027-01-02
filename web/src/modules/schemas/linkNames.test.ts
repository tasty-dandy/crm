import { expect, test, vi } from "vitest";
import type { Field } from "../../api/types/Field.ts";
import type { LinkedRecord } from "../../api/types/LinkedRecord.ts";
import { linkNames } from "./linkNames.ts";
import type { ExtendedSchema } from "./schema.ts";
import { valueText } from "./values.ts";

const record = (id: string, archived = false): LinkedRecord => ({ id, name: `Nom ${id}`, archived });

test("names are asked for together, once, by object", async () => {
  vi.useFakeTimers();
  const load = vi.fn(async (_: string, ids: string[]) =>
    ids.filter((id) => id !== "x").map((id) => record(id)),
  );
  const names = linkNames(load);
  const told = vi.fn();
  const stop = names.subscribe(told);
  expect(names.get("accounts", "a")).toBeUndefined();
  names.get("accounts", "x");
  names.get("accounts", "a");
  names.get("contacts", "a");
  await vi.runAllTimersAsync();
  expect(load.mock.calls).toEqual([
    ["accounts", ["a", "x"]],
    ["contacts", ["a"]],
  ]);
  expect(names.get("accounts", "a")).toEqual(record("a"));
  // None that this person sees.
  expect(names.get("accounts", "x")).toBeNull();
  expect(told).toHaveBeenCalledTimes(2);

  // Still shown while it is read again.
  names.expire();
  expect(names.get("accounts", "a")).toEqual(record("a"));
  await vi.runAllTimersAsync();
  expect(load).toHaveBeenCalledTimes(3);

  // A failure is not asked again and again.
  load.mockRejectedValue(new Error("away"));
  names.get("accounts", "b");
  await vi.runAllTimersAsync();
  expect(names.get("accounts", "b")).toBeUndefined();
  await vi.runAllTimersAsync();
  expect(load).toHaveBeenCalledTimes(4);
  stop();
  names.keep("accounts", record("b"));
  expect(names.get("accounts", "b")).toEqual(record("b"));

  const many = Array.from({ length: 150 }, (_, index) => `m${index}`);
  for (const id of many) names.get("accounts", id);
  await vi.runAllTimersAsync();
  expect(load.mock.calls.slice(4).map(([, ids]) => ids.length)).toEqual([100, 50]);
  vi.useRealTimers();
});

test("a link is told by the name of its record, never by its id", () => {
  const field = {
    id: "f", schema_id: "s", key: "account", labels: { fr: "Compte" }, type: "link",
    multiple: false, required: false, list: null, nested_schema_id: null, target: "accounts",
    format: null,
    masked: false, visible_characters: 4, seen_by: [], needs_approval: false, approvers: [], accepts: null, max_size: null, formula: null, numbering: null, among_team: null, opens_record: false, tells_history: false, only_one: false, always_one: false, personal: false, searchable: false, norm: null, minimum: null, maximum: null, guard: null, search_guard: null, position: 0, archived_at: null,
    column_name: "x_account",
  } satisfies Field;
  const names = linkNames<LinkedRecord>(async () => []);
  names.keep("accounts", record("a"));
  names.keep("accounts", record("b", true));
  const schema = { id: "s", fields: [field], lists: [], norms: [], names };
  const schemas = [schema as unknown as ExtendedSchema];
  expect(valueText(field, "a", schemas)).toBe("Nom a");
  expect(valueText(field, "b", schemas)).toBe("Nom b (archivé)");
  expect(valueText(field, "c", schemas)).toBe("…");
  expect(valueText(field, "c", [])).toBe("…");
});
