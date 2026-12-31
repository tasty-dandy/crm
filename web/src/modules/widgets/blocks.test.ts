import { expect, test } from "vitest";
import { formInReach } from "./arrange/editor.ts";

const table = (object: string, block: string) => ({ kind: "object", object, block });
const data = {
  structure: {
    tables: [table("account", "base"), table("m_claims:claim", "claims")],
    blocks: [{ key: "base" }],
  },
  modules: [
    { key: "sales", needs: ["base"] },
    { key: "desk", needs: [] },
    { key: "claims", needs: ["sales"] },
  ],
};
const formOf = (module: string | null) => ({ form: module && { id: "1", module } });
const has = (form: string | null, object: string, page: string | null = null) =>
  formInReach({ ...data, screen: { module: page } } as never, formOf(form) as never, object);

test("a widget has the forms of its module, and of those that this one needs", () => {
  expect(has(null, "m_claims:claim")).toBe(true);
  expect(has("claims", "m_claims:claim")).toBe(true);
  expect(has("sales", "m_claims:claim")).toBe(true);
  expect(has("desk", "m_claims:claim")).toBe(false);
});

test("on the objects of the program, the module of the form needs the base one", () => {
  expect(has("sales", "account")).toBe(true);
  expect(has("desk", "account")).toBe(false);
  // The page of a module needs that of the form there, and only there.
  expect(has("sales", "account", "claims")).toBe(true);
  expect(has("sales", "account", "desk")).toBe(false);
  expect(has("sales", "m_claims:claim", "desk")).toBe(true);
});
