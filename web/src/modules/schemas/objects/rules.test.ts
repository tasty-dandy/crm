import { beforeEach, expect, test } from "vitest";
import type { Norm } from "../../../api/types/Norm.ts";
import { load } from "../../../i18n/index.ts";
import type { Property } from "../../../property-grid/index.ts";
import { changedRules, NO_RULES, normProperty, rulesToSend, ruleValues } from "./rules.ts";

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
const asked: Property = {
  key: "norm",
  label: "Norme",
  group: "entry",
  type: "choice",
  choices: [
    { value: "schemas.siret", label: "SIRET", group: "Du CRM" },
    { value: "agency", label: "Code agence", group: "De l'entreprise" },
  ],
};

test("a text chooses a norm of the CRM or of the company", () => {
  const options = { norms: NORMS, norm: "agency", name: "Norélia", onOpen: () => {} };
  const property = normProperty(asked, options);
  expect(property).toMatchObject({ key: "norm", help: "Exemple : x-agency" });
  expect(property.type === "choice" && property.choices.map(({ label, group }) => [label, group]))
    .toEqual([
      ["Aucune", undefined],
      ["SIRET", "Du CRM"],
      ["Code agence", "De Norélia"],
      ["＋ Nouvelle norme", undefined],
    ]);
  expect(changedRules("text", NO_RULES, "norm", "agency")).toEqual({ ...NO_RULES, norm: "agency" });
  expect(changedRules("text", { ...NO_RULES, norm: "agency" }, "norm", null)).toEqual(NO_RULES);
});

test("a number has limits", () => {
  expect(changedRules("number", NO_RULES, "minimum", 0)).toEqual({ ...NO_RULES, minimum: 0 });
  expect(changedRules("number", { ...NO_RULES, minimum: 5 }, "minimum", null)).toEqual(NO_RULES);
  expect(changedRules("text", NO_RULES, "required", true)).toBeNull();
});

test("a date has no limit, the day when it is typed, or a fixed day", () => {
  const today = changedRules("date", NO_RULES, "minimum.kind", "today")!;
  expect(today.minimum).toBe("today");
  const fixed = changedRules("date", today, "minimum.kind", "fixed")!;
  expect(ruleValues(fixed)).toMatchObject({ "minimum.kind": "fixed", "maximum.kind": "none" });
  expect(() => rulesToSend(fixed)).toThrow();
  const chosen = changedRules("date", fixed, "minimum", "2026-01-31")!;
  expect(rulesToSend(chosen)).toEqual({ ...NO_RULES, minimum: "2026-01-31" });
  // Emptied, it is still a fixed day.
  expect(ruleValues(changedRules("date", chosen, "minimum", null)!)["minimum.kind"]).toBe("fixed");
});
