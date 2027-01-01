import { expect, test } from "vitest";
import { lastDayOf } from "./apiAccess.ts";

test("the end of a key is a day where the company is", () => {
  const evening = new Date("2027-12-31T23:30:00Z");
  const last = (choice: "days" | "year" | "date" | "never", zone = "Europe/Paris") =>
    lastDayOf(choice, "2030-05-01", zone, evening);
  expect(last("days")).toBe("2028-03-31");
  expect(last("year")).toBe("2029-01-01");
  expect(last("year", "America/Martinique")).toBe("2028-12-31");
  expect(last("date")).toBe("2030-05-01");
  expect(last("never")).toBeNull();
  const leap = new Date("2028-02-29T12:00:00Z");
  expect(lastDayOf("year", "", "Europe/Paris", leap)).toBe("2029-02-28");
});
