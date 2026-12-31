import { beforeEach, expect, test } from "vitest";
import type { Norm } from "../../../api/types/Norm.ts";
import { load } from "../../../i18n/index.ts";
import { changedRules, NO_RULES, ruleProperties, rulesToSend, ruleValues } from "./rules.ts";

beforeEach(() => load("fr-FR"));

const norm = (key: string, module: string | null, name: string): Norm => ({
  id: key,
  key,
  module,
  labels: { fr: name },
  pattern: null,
  example: `x-${key}`,
  messages: {},
});
const NORMS = [norm("schemas.siret", "schemas", "SIRET"), norm("agency", null, "Code agence")];
const shown = (type: "text" | "number" | "date" | "boolean", rules = NO_RULES) =>
  ruleProperties({
    type,
    rules,
    readOnly: false,
    norms: NORMS,
    name: "Norélia",
    onOpen: () => {},
  });

test("a text chooses a norm of the CRM or of the company", () => {
  const [property] = shown("text", { ...NO_RULES, norm: "agency" });
  expect(property).toMatchObject({ key: "norm", help: "Exemple : x-agency" });
  expect(property!.type === "choice" && property!.choices.map(({ label, group }) => [label, group]))
    .toEqual([
      ["Aucune", undefined],
      ["SIRET", "Du CRM"],
      ["Code agence", "De Norélia"],
      ["＋ Nouvelle norme", undefined],
    ]);
  expect(changedRules("text", NO_RULES, "norm", "agency")).toEqual({ ...NO_RULES, norm: "agency" });
  expect(changedRules("text", { ...NO_RULES, norm: "agency" }, "norm", null)).toEqual(NO_RULES);
});

test("a number has limits, and the others nothing", () => {
  expect(shown("number").map(({ key }) => key)).toEqual(["minimum", "maximum"]);
  expect(changedRules("number", NO_RULES, "minimum", 0)).toEqual({ ...NO_RULES, minimum: 0 });
  expect(changedRules("number", { ...NO_RULES, minimum: 5 }, "minimum", null)).toEqual(NO_RULES);
  expect(shown("boolean")).toEqual([]);
  expect(changedRules("text", NO_RULES, "required", true)).toBeNull();
});

test("a date has no limit, the day when it is typed, or a fixed day", () => {
  expect(shown("date").map(({ key }) => key)).toEqual(["minimum.kind", "maximum.kind"]);
  const today = changedRules("date", NO_RULES, "minimum.kind", "today")!;
  expect(today.minimum).toBe("today");
  const fixed = changedRules("date", today, "minimum.kind", "fixed")!;
  expect(shown("date", fixed).map(({ key }) => key)).toEqual([
    "minimum.kind",
    "minimum",
    "maximum.kind",
  ]);
  expect(ruleValues(fixed)).toMatchObject({ "minimum.kind": "fixed", "maximum.kind": "" });
  expect(() => rulesToSend(fixed)).toThrow();
  const chosen = changedRules("date", fixed, "minimum", "2026-01-31")!;
  expect(rulesToSend(chosen)).toEqual({ ...NO_RULES, minimum: "2026-01-31" });
  // Emptied, it is still a fixed day.
  expect(ruleValues(changedRules("date", chosen, "minimum", null)!)["minimum.kind"]).toBe("fixed");
});
