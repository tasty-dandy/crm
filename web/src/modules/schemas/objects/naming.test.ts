import { expect, test } from "vitest";
import type { TenantAccess } from "../../../api/types/TenantAccess.ts";
import { keyFor } from "../keys.ts";
import { englishName, keyOf, namesToSend, otherLanguages } from "./naming.ts";

type Tenant = Pick<TenantAccess, "culture" | "cultures">;
const french: Tenant = { culture: "fr-FR", cultures: ["fr-FR", "de-DE"] };
const both: Tenant = { culture: "fr-FR", cultures: ["fr-FR", "en-GB", "de-DE"] };
const english: Tenant = { culture: "en-GB", cultures: ["en-GB", "fr-FR"] };

test("the name in English is asked once, unless it is the language of the company", () => {
  const asked = (tenant: Tenant) =>
    englishName(tenant, false, "labels.").map(({ key }) => key);
  expect(asked(french)).toEqual(["labels.en"]);
  expect(asked(both)).toEqual(["labels.en"]);
  expect(asked(english)).toEqual([]);
  expect(otherLanguages(both)).toEqual(["de"]);
  expect(otherLanguages(english)).toEqual(["fr"]);
});

test("the key comes from the name in English", () => {
  const labels = { fr: "Horaires de livraison", en: "Delivery hours" };
  expect(keyOf(labels, [], keyFor)).toBe("delivery_hours");
  expect(keyOf(labels, ["delivery_hours"], keyFor)).toBe("delivery_hours_2");
  expect(keyOf({ fr: "Horaires", en: " " }, [], keyFor)).toBe("");
});

test("it is a translation only when the company uses English", () => {
  const labels = { fr: "Horaires", en: "Hours" };
  expect(namesToSend(both, labels, "labels.")).toEqual(labels);
  expect(namesToSend(french, labels, "labels.")).toEqual({ fr: "Horaires" });
  expect(namesToSend(english, { en: "Hours" }, "labels.")).toEqual({ en: "Hours" });
  expect(() => namesToSend(french, { fr: "Horaires" }, "new_list.labels.")).toThrow(
    expect.objectContaining({ field: "new_list.labels.en" }),
  );
  // The server asks for the other one first.
  expect(namesToSend(french, {}, "labels.")).toEqual({});
});
