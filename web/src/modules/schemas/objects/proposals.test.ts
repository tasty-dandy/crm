import { expect, test } from "vitest";
import type { TenantAccess } from "../../../api/types/TenantAccess.ts";
import type { Property } from "../../../property-grid/index.ts";
import { canPropose, englishName, proposable } from "./naming.ts";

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

test("the name in English is proposed wherever it makes a key", () => {
  const fresh = [name("labels.fr"), ...englishName(french, false, "labels.")];
  const pair = { from: "fr", to: "en", name: "labels.fr", other: "labels.en" };
  expect(proposable(french, fresh, false)).toEqual([pair]);
  const list = [name("list.labels.fr"), ...englishName(french, false, "list.labels.")];
  expect(proposable(french, [...fresh, ...list], false)).toHaveLength(2);
  // A translation of something that is there already.
  expect(proposable(french, [name("labels.fr"), name("labels.en")], false)).toEqual([]);
  const locked = [name("labels.fr"), ...englishName(french, true, "labels.")];
  expect(proposable(french, locked, true)).toEqual([]);
});

test("for something new, each language is, in both directions with English first", () => {
  const all = ["plurals.fr", "plurals.en", "plurals.de"].map(name);
  const german = { ...french, cultures: ["fr-FR", "de-DE"] } as typeof french;
  expect(proposable(german, all, true).map(({ to }) => to)).toEqual(["en", "de"]);
  const english: typeof french = { culture: "en-GB", cultures: ["en-GB", "fr-FR"] };
  const there = proposable(english, [name("labels.en"), name("labels.fr")], true);
  expect(there.map(({ from, to }) => [from, to])).toEqual([
    ["en", "fr"],
    ["fr", "en"],
  ]);
});
