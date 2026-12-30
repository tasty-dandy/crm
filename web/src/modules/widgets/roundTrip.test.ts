import { expect, test } from "vitest";
import { newWidgetPath, widgetPath, widgetTripOf } from "./roundTrip.ts";

const TRIP = { screen: "account", back: "fiches/account/7/personnaliser?reprise=1", from: "Équipe & co" };
const read = (address: string) => widgetTripOf(new URLSearchParams(address.split("?")[1] ?? ""));

test("the address says where to go back to", () => {
  expect(read(newWidgetPath(TRIP))).toEqual(TRIP);
  expect(read(widgetPath("12", TRIP))).toEqual(TRIP);
  expect(read(widgetPath("12"))).toBeNull();
});

test("nobody is led out of the tenant", () => {
  for (const back of ["https://example.com", "//example.com", "../autre"]) {
    expect(read(newWidgetPath({ ...TRIP, back }))).toBeNull();
  }
});
