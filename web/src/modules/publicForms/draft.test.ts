import { expect, test } from "vitest";
import { ApiError } from "../../api/error.ts";
import type { PublicFormField } from "../../api/types/PublicFormField.ts";
import {
  aboutObject,
  embedCode,
  EMPTY,
  formKeyOf,
  freeFields,
  isToldBeside,
  lackingIn,
  moved,
  written,
} from "./draft.ts";

const field = (key: string, needed = false): PublicFormField => ({
  field: key,
  labels: { fr: key },
  help: null,
  type: "text",
  format: null,
  multiple: false,
  required: needed,
  choices: [],
  needed,
});
const fields = [field("name", true), field("extended.email"), field("extended.city", true)];

test("a form starts with what a new record needs", () => {
  const lead = { object: "m_sales:lead", labels: { fr: "Lead" }, rules: [{ key: "email", labels: { fr: "E-mail" } }], fields };
  const draft = aboutObject({ ...EMPTY, presets: { old: 1 } }, lead);
  expect(draft.rule).toBe("email");
  expect(draft.presets).toEqual({});
  expect(draft.questions.map((one) => one.field)).toEqual(["name", "extended.city"]);
  expect(lackingIn(fields, draft)).toEqual([]);
  // It asks something in any case.
  const free = aboutObject(EMPTY, { ...lead, rules: [], fields: [field("a"), field("b")] });
  expect([free.rule, free.questions.length]).toEqual([null, 1]);
});

test("what nothing gives for sure is told", () => {
  const draft = { ...EMPTY, questions: [{ field: "name", required: false }], presets: {} };
  expect(lackingIn(fields, draft).map((one) => one.field)).toEqual(["name", "extended.city"]);
  const given = { ...draft, presets: { "extended.city": "Lyon" } };
  expect(lackingIn(fields, given).map((one) => one.field)).toEqual(["name"]);
  expect(freeFields(fields, given).map((one) => one.field)).toEqual(["extended.email"]);
});

test("questions change places", () => {
  expect(moved(["a", "b", "c"], 1, -1)).toEqual(["b", "a", "c"]);
  expect(moved(["a", "b", "c"], 1, 1)).toEqual(["a", "c", "b"]);
  expect(moved(["a", "b"], 0, -1)).toEqual(["a", "b"]);
});

test("its key comes from its name in English", () => {
  expect(formKeyOf({ fr: "Contact" })).toBe("");
  expect(formKeyOf({ en: "Ask for a demonstration of the product" })).toBe("ask_for_a_demonstration_of_the");
});

test("nothing written is nothing", () => {
  expect(written({ fr: " ", en: "" })).toBeNull();
  expect(written({ fr: "Merci", en: "" })).toEqual({ fr: "Merci", en: "" });
});

test("a name cannot add anything to the code of a page", () => {
  const code = embedCode("https://crm.example/f/abc", '"><script>x</script>', 2);
  expect(code).not.toContain("<script>");
  expect(code).toContain('title="&quot;>&lt;script>x&lt;/script>"');
});

test("what is refused is told once", () => {
  const on = (path: string) => isToldBeside(new ApiError(422, "invalid", path));
  for (const path of ["labels.fr", "questions[2].field", "presets.extended.city", "consent.text.fr", "page"]) {
    expect(on(path), path).toBe(true);
  }
  expect(on("key")).toBe(false);
  expect(isToldBeside(new Error("a bug"))).toBe(false);
});
