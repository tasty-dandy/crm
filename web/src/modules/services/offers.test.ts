import { expect, test } from "vitest";
import type { ServiceOffer } from "../../api/types/ServiceOffer.ts";
import { offersOf } from "./offers.ts";

const offer = (module: string | null, key: string): ServiceOffer => ({
  name: `${module === null ? "crm" : `m_${module}`}:${key}`,
  key,
  labels: { fr: key },
  module,
  category: null,
  results: [],
  context: [],
  undoable: module === null,
  lasts: false,
});

test("the services of a module come first, and those of the CRM last", () => {
  const offers = [
    offer(null, "fill"),
    offer("postal", "zone"),
    offer("claims", "sms"),
    offer("postal", "address"),
    offer(null, "assign"),
  ];
  expect(offersOf(offers, "postal").map(({ name }) => name)).toEqual([
    "m_postal:address",
    "m_postal:zone",
    "m_claims:sms",
    "crm:assign",
    "crm:fill",
  ]);
});
