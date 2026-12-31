import { expect, test } from "vitest";
import { expiryOf } from "./environments.ts";

test("a key is good until the end of its last day, and warned of two weeks before", () => {
  const now = new Date(2027, 0, 16, 23, 30);
  expect(expiryOf("2027-01-15", now)).toBe("past");
  expect(expiryOf("2027-01-16", now)).toBe("soon");
  expect(expiryOf("2027-01-30", now)).toBe("soon");
  expect(expiryOf("2027-01-31", now)).toBe("later");
});
