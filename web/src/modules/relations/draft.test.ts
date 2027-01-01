import { expect, test } from "vitest";
import type { Property } from "../../property-grid/index.ts";
import { choicesIn, offeredIn, textsIn } from "./draft.ts";

const choice = (key: string, values: string[], readOnly = false): Property => ({
  key,
  label: key,
  group: "general",
  type: "choice",
  readOnly,
  choices: values.map((value) => ({ value, label: value })),
});

test("what another module does not have is not sent", () => {
  const draft = { source: "account", target: "m_sales:deal", guard: "big", "labels.fr": "Lié à" };
  const properties = [choice("source", ["account"]), choice("target", ["account"])];
  const left = offeredIn(draft, properties);
  expect(left).toEqual({ ...draft, target: null });
  expect(choicesIn(left)).toMatchObject({ source: "account", target: null, middle: null });
});

test("what can no longer change stays, offered or not", () => {
  const draft = { source: "m_old:thing" };
  expect(offeredIn(draft, [choice("source", [], true)])).toEqual(draft);
});

test("each language has its name", () => {
  const draft = { "labels.fr": "Apporté par", "labels.en": "Brought by", "inverse.fr": "A apporté" };
  expect(textsIn(draft, "labels")).toEqual({ fr: "Apporté par", en: "Brought by" });
  expect(textsIn(draft, "inverse")).toEqual({ fr: "A apporté" });
});
