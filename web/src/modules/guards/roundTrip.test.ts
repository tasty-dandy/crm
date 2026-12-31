import { expect, test } from "vitest";
import { guardPath, newGuardPath, roundTripOf } from "./roundTrip.ts";

const read = (path: string) => roundTripOf(new URL(path, "http://crm.test").searchParams);

test("the page of guards knows where to go back", () => {
  const trip = {
    object: "account",
    other: null,
    back: "objets/account?bloc=2",
    from: "Restaurateur & Cie",
  };
  expect(read(newGuardPath(trip))).toEqual(trip);
  expect(read(guardPath("1", trip))).toEqual(trip);
  expect(read(newGuardPath({ ...trip, other: "contact" }))).toEqual({ ...trip, other: "contact" });
});

test("a link leads nowhere outside the company", () => {
  for (const back of ["https://evil.test", "//evil.test", "/../x", "\\evil.test", ""]) {
    expect(read(newGuardPath({ object: "account", other: null, back, from: "x" }))).toBeNull();
  }
  expect(read("guards/nouveau")).toBeNull();
});
