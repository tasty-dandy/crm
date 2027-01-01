import { expect, test } from "vitest";
import type { TenantAccess } from "../../../api/types/TenantAccess.ts";
import type { Property } from "../../../property-grid/index.ts";
import { canPropose, englishName, namesAskedIn } from "./naming.ts";

const french: Pick<TenantAccess, "culture" | "cultures"> = {
  culture: "fr-FR",
  cultures: ["fr-FR", "en-GB"],
};
const name = (key: string): Property => ({ key, label: key, group: "general", type: "text" });

test("a name typed by hand is never replaced", () => {
  expect(canPropose("", null)).toBe(true);
  expect(canPropose(" ", "Opportunity")).toBe(true);
  expect(canPropose("Opportunity", "Opportunity")).toBe(true);
  expect(canPropose("Deal", "Opportunity")).toBe(false);
  expect(canPropose("Deal", null)).toBe(false);
});

test("only the names of something new are proposed, not translations", () => {
  const fresh = [name("labels.fr"), ...englishName(french, false, "labels.")];
  expect(namesAskedIn(french, fresh)).toEqual([{ name: "labels.fr", english: "labels.en" }]);
  const list = [name("list.labels.fr"), ...englishName(french, false, "list.labels.")];
  expect(namesAskedIn(french, [...fresh, ...list])).toHaveLength(2);
  expect(namesAskedIn(french, [name("labels.fr"), name("labels.en")])).toEqual([]);
  expect(namesAskedIn(french, [name("labels.fr"), ...englishName(french, true, "labels.")])).toEqual([]);
  expect(namesAskedIn({ culture: "en-GB", cultures: ["en-GB", "fr-FR"] }, fresh)).toEqual([]);
});
