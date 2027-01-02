import { describe, expect, test } from "vitest";
import type { Field } from "../../api/types/Field.ts";
import type { AvailablePreset } from "../../api/types/AvailablePreset.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import { chosen, completed, filledBy, restarted, startWith, typedIn, withGiven } from "./start.ts";

const property = (key: string, multiple = false): Field => ({
  id: key,
  schema_id: "s",
  key,
  labels: { fr: key },
  type: "text",
  multiple,
  required: false,
  list: null,
  nested_schema_id: null, target: null,
  format: null,
  masked: false, visible_characters: 4, seen_by: [], needs_approval: false, approvers: [], accepts: null, max_size: null, formula: null, numbering: null, among_team: null, opens_record: false, tells_history: false, only_one: false, always_one: false, personal: false, searchable: false,
  norm: null,
  minimum: null,
  maximum: null, guard: null, search_guard: null,
  position: 0,
  archived_at: null,
  column_name: null,
});
type Values = { [key: string]: JsonValue };
const preset = (fields: Values, extended: Values = {}): AvailablePreset => ({
  id: "p",
  target: "accounts.addresses",
  labels: { fr: "p" },
  fields,
  extended,
  is_default: false,
});

const properties = [property("door"), property("tags", true)];
const usual = { fields: { city: "", country: "FR" }, extended: { door: "", tags: [] } };
const start = (one: AvailablePreset | null) => startWith(usual, one, properties, []);
const spain = preset({ country: "ES", gone: "x" }, { door: "B", tags: ["a"], gone: "x" });
const madrid = preset({ city: "Madrid", country: "ES" });

describe("a form that starts with a preset", () => {
  test("has its values, over those it always has", () => {
    expect(start(null)).toEqual(usual);
    expect(start(spain)).toEqual({
      fields: { city: "", country: "ES" },
      extended: { door: "B", tags: ["a"] },
    });
    expect(filledBy(spain)).toContain("extended.door");
    expect(typedIn(start(spain), start(spain))).toEqual([]);
  });

  test("keeps what was typed when the preset changes", () => {
    const now = { fields: { city: "Vigo", country: "ES" }, extended: { door: "B", tags: ["a"] } };
    expect(typedIn(now, start(spain))).toEqual(["city"]);
    expect(restarted(now, start(spain), start(madrid))).toEqual({
      fields: { city: "Vigo", country: "ES" },
      extended: { door: "", tags: [] },
    });
    expect(restarted(now, start(spain), start(null)).fields).toEqual({
      city: "Vigo",
      country: "FR",
    });
  });

  test("never changes what the new row is made for", () => {
    const given = { door: "A", gone: "x" };
    const opened = withGiven(start(spain), given, properties, []);
    expect(opened).toEqual({
      fields: { city: "", country: "ES" },
      extended: { door: "A", tags: ["a"] },
    });
  });

  test("keeps a value that was erased", () => {
    const now = { fields: { city: "", country: "ES" }, extended: { door: "", tags: [] } };
    expect(typedIn(now, start(spain))).toEqual(["extended.door", "extended.tags"]);
    const other = preset({}, { door: "C" });
    expect(restarted(now, start(spain), start(other)).extended).toEqual({ door: "", tags: [] });
  });

  test("takes a result of a service, then another one, and keeps what was corrected", () => {
    const quai = { fields: { city: "Marseille" }, extended: { door: "B" } };
    const rue = { fields: { country: "BE" }, extended: {} };
    const opened = start(spain);
    const first = chosen(opened, opened, quai, null, properties, []);
    expect(first).toEqual({
      fields: { city: "Marseille", country: "ES" },
      extended: { door: "B", tags: ["a"] },
    });
    // What only the first one had goes.
    expect(chosen(first, opened, rue, quai, properties, []).fields).toEqual({
      city: "",
      country: "BE",
    });
    const corrected = { ...first, fields: { ...first.fields, city: "Aix" } };
    expect(chosen(corrected, opened, rue, quai, properties, []).fields.city).toBe("Aix");
  });
});

test("what another record has completes what is not typed", () => {
  const now = { fields: { city: "Vigo", country: "" }, extended: { door: "", tags: ["b"] } };
  const other = { fields: { city: "Madrid", country: "ES", gone: "x" }, extended: { door: "B", tags: ["a"] } };
  expect(completed(now, other, properties, [])).toEqual({
    fields: { city: "Vigo", country: "ES" },
    extended: { door: "B", tags: ["b"] },
  });
});
