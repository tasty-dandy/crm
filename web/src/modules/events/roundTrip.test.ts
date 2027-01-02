import { expect, test } from "vitest";
import { eventTripOf, fullKey, newEventPath } from "./roundTrip.ts";

test("the key of an event says where it comes from", () => {
  expect(fullKey("cases", null, "standby")).toBe("cases.standby");
  expect(fullKey("cases", "support_case", "standby")).toBe("cases.support_case.standby");
  expect(fullKey("cases", "support_case", "")).toBe("");
  expect(fullKey("", null, "standby")).toBe("");
});

test("the workflow that asks for an event is in the address", () => {
  const trip = {
    module: "cases",
    workflow: "support_case",
    name: "Standby",
    back: "objets/workflows/1",
    from: "Support case",
  };
  const [, query] = newEventPath(trip).split("?");
  expect(eventTripOf(new URLSearchParams(query))).toEqual(trip);
});
