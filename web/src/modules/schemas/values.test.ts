import { describe, expect, test } from "vitest";
import type { Field } from "../../api/types/Field.ts";
import type { ExtendedSchema } from "./schema.ts";
import { keyFor, listKeyFor, valueKeyFor } from "./keys.ts";
import { draftsOf, valuesOf, valueText, withdrawnIn } from "./values.ts";

function field(key: string, type: Field["type"], more: Partial<Field> = {}): Field {
  return {
    id: key,
    schema_id: "s",
    key,
    labels: { fr: key },
    type,
    multiple: false,
    required: false,
    list: null,
    nested_schema_id: null, target: null, format: null, masked: false, visible_characters: 4, seen_by: [], needs_approval: false, approvers: [], accepts: null, max_size: null, formula: null, numbering: null, among_team: null, opens_record: false, tells_history: false, only_one: false, always_one: false, personal: false, searchable: false, norm: null, minimum: null, maximum: null, guard: null, search_guard: null,
    position: 0,
    archived_at: null,
    column_name: null,
    ...more,
  };
}

const site: ExtendedSchema = {
  id: "site",
  target: null,
  name: "Site",
  created_at: "",
  archived_at: null,
  lists: [], norms: [],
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
    expect(text(2, values.sites as never)).toBe("1 élément");
    expect(valueText(field("d", "date"), "2026-12-27", [])).toBe("27 décembre 2026");
  });
});

test("a value of a list is shown by its name, even deleted since", () => {
  const color = field("color", "list", { list: "colors", multiple: true });
  const value = { id: "1", parent_id: null, position: 0, archived_at: null };
  const schema: ExtendedSchema = {
    ...site,
    id: "s",
    fields: [color],
    lists: [
      {
        key: "colors",
        labels: { fr: "Couleurs" },
        tree: true,
        own: true, module: null,
        values: [
          { ...value, key: "red", labels: { fr: "Rouge" } },
          { ...value, id: "2", key: "dark", parent_id: "1", labels: { fr: "Foncé" } },
        ],
        former: [{ key: "blue", labels: { fr: "Bleu" } }],
      },
    ],
  };
  expect(valueText(color, ["red", "dark", "blue"], [schema])).toBe("Rouge, Rouge › Foncé, Bleu");
  // The lists are not read yet.
  expect(valueText(color, ["red"], [])).toBe("red");

  // Those withdrawn since are to change: what is not in the list any more is one of them.
  const list = schema.lists[0]!;
  const withdrawn = list.values.map((one) =>
    one.key === "red" ? { ...one, archived_at: "2026-12-30T00:00:00Z" } : one,
  );
  const later = { ...schema, lists: [{ ...list, values: withdrawn }] };
  expect(withdrawnIn(color, ["red", "dark"], [schema])).toEqual([]);
  expect(withdrawnIn(color, ["blue"], [schema])).toEqual(["Bleu"]);
  expect(withdrawnIn(color, ["red", "dark"], [later])).toEqual(["Rouge", "Rouge › Foncé"]);
  expect(withdrawnIn(color, "", [later])).toEqual([]);
  expect(withdrawnIn(color, ["red"], [])).toEqual([]);
  // Nobody can choose another in an archived field.
  expect(withdrawnIn({ ...color, archived_at: "2026-12-30T00:00:00Z" }, ["red"], [later])).toEqual([]);
  // In a group too.
  const group = field("paints", "object", { multiple: true, nested_schema_id: "s" });
  expect(withdrawnIn(group, [{ color: ["red"] }], [later])).toEqual(["Rouge"]);
});

test("keys come from labels, and are never used twice", () => {
  expect(keyFor("Chiffre d'affaires (k€)", [])).toBe("chiffre_d_affaires_k");
  expect(keyFor("Été", ["ete", "ete_2"])).toBe("ete_3");
  expect(keyFor("2e site", [])).toBe("p_2e_site");
  expect(keyFor("公司", [])).toBe("p");
  expect(listKeyFor("Contact sources", ["contact_sources"])).toBe("contact_sources_2");
  expect(listKeyFor("公司", [])).toBe("list");
  expect(valueKeyFor("Site web", ["salon"])).toBe("site_web");
  expect(valueKeyFor("2e choix", [])).toBe("2e_choix");
  expect(valueKeyFor("公司", ["value"])).toBe("value_2");
});
