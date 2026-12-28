import { describe, expect, test } from "vitest";
import type { Field } from "../../api/types/Field.ts";
import type { SchemaDetail } from "../../api/types/SchemaDetail.ts";
import { keyFor } from "./keys.ts";
import { draftsOf, valuesOf, valueText } from "./values.ts";

function field(key: string, type: Field["type"], more: Partial<Field> = {}): Field {
  return {
    id: key,
    schema_id: "s",
    key,
    labels: { fr: key },
    type,
    multiple: false,
    required: false,
    options: [],
    nested_schema_id: null,
    position: 0,
    archived_at: null,
    column_name: null,
    ...more,
  };
}

const site: SchemaDetail = {
  id: "site",
  target: null,
  name: "Site",
  created_at: "",
  archived_at: null,
  fields: [
    field("city", "text"),
    field("surface", "number"),
    field("old", "text", { archived_at: "2026-01-01T00:00:00Z" }),
  ],
};
const fields = [
  field("size", "number"),
  field("signed", "boolean"),
  field("sites", "object", { multiple: true, nested_schema_id: "site" }),
  field("tags", "text", { multiple: true }),
];
const values = {
  size: 12.5,
  signed: false,
  sites: [{ city: "Nantes", surface: 240, old: "kept" }],
  tags: ["a"],
};

describe("custom property values", () => {
  test("typing nothing changes nothing, not even archived properties", () => {
    expect(valuesOf(fields, draftsOf(fields, values, [site]), [site])).toEqual(values);
  });

  test("empty values are left out, but keep their place in a list", () => {
    const drafts = { size: " ", signed: "", sites: [{ city: "" }, { city: "Angers" }], tags: [] };
    expect(valuesOf(fields, drafts, [site])).toEqual({ sites: [null, { city: "Angers" }] });
  });

  test("numbers are read as people write them", () => {
    const read = (size: string) => valuesOf(fields, { size }, [])["size"];
    expect(read("1 234,5")).toBe(1234.5);
    // Refused by the server, which explains why.
    expect(read("douze")).toBe("douze");
  });

  test("values are shown on one line", () => {
    const text = (index: number, value: never) => valueText(fields[index]!, value, [site]);
    expect(text(1, false as never)).toBe("Non");
    const color = field("color", "choice", {
      options: [{ value: "red", labels: { fr: "Rouge" } }],
    });
    expect(valueText(color, "red", [])).toBe("Rouge");
    // Withdrawn since.
    expect(valueText(color, "blue", [])).toBe("blue");
    expect(text(2, values.sites as never)).toBe("1 élément");
    expect(valueText(field("d", "date"), "2026-12-27", [])).toBe("27 décembre 2026");
  });
});

test("keys come from labels, and are never used twice", () => {
  expect(keyFor("Chiffre d'affaires (k€)", [])).toBe("chiffre_d_affaires_k");
  expect(keyFor("Été", ["ete", "ete_2"])).toBe("ete_3");
  expect(keyFor("2e site", [])).toBe("p_2e_site");
  expect(keyFor("公司", [])).toBe("p");
});
