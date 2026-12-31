import { describe, expect, test } from "vitest";
import type { Field } from "../../api/types/Field.ts";
import type { AvailablePreset } from "../../api/types/AvailablePreset.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import { filledBy, restarted, startWith, typedIn } from "./start.ts";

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
  norm: null,
  minimum: null,
  maximum: null,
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

  test("keeps a value that was erased", () => {
    const now = { fields: { city: "", country: "ES" }, extended: { door: "", tags: [] } };
    expect(typedIn(now, start(spain))).toEqual(["extended.door", "extended.tags"]);
    const other = preset({}, { door: "C" });
    expect(restarted(now, start(spain), start(other)).extended).toEqual({ door: "", tags: [] });
  });
});
