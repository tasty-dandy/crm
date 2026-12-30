import { expect, test } from "vitest";
import type { Field } from "../../../api/types/Field.ts";
import type { FieldType } from "../../../api/types/FieldType.ts";
import { propertyOf, typedAs, valueIn } from "./referenceFields.ts";

const field = (type: FieldType, multiple = false) =>
  ({ id: "1", key: "price", labels: { fr: "Prix" }, type, multiple, required: true, minimum: null, maximum: null }) as Field;

test("what is typed in the grid is kept as in a form", () => {
  for (const [type, value] of [
    ["number", 29.5],
    ["boolean", false],
    ["date", "2026-12-30"],
    ["text", "Un prix"],
    ["list", "month"],
  ] as const) {
    expect(valueIn(field(type), typedAs(value))).toBe(value);
    expect(valueIn(field(type), typedAs(null))).toBeNull();
    expect(propertyOf(field(type), "", [])).toMatchObject({
      key: "extended.price",
      label: "Prix",
      required: true,
    });
  }
  expect(typedAs(29.5)).toBe("29,5");
});

test("several values and groups have inputs of their own", () => {
  expect(propertyOf(field("text", true), [], [])).toBeNull();
  expect(propertyOf(field("object"), {}, [])).toBeNull();
  expect(valueIn(field("text", true), ["a"])).toBeNull();
});
