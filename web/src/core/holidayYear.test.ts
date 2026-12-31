import { expect, test } from "vitest";
import type { Holiday } from "../api/types/Holiday.ts";
import {
  countDaysOff,
  dayFrom,
  firstDayOff,
  kindOfDay,
  lastOfMonth,
  markedDays,
  placesBefore,
} from "./holidayYear.ts";

const holiday = (date: string, more: Partial<Holiday> = {}): Holiday => ({
  date,
  observed: date,
  name: date,
  names: {},
  free: true,
  optional: false,
  regions: [],
  exceptions: [],
  ...more,
});

test("a day off that is moved is marked on both dates", () => {
  const days = markedDays([holiday("2026-05-31", { observed: "2026-06-01", optional: true })]);
  expect([...days.keys()]).toEqual(["2026-05-31", "2026-06-01"]);
  expect(days.get("2026-05-31")).toMatchObject([{ kind: "optional", instead: false }]);
  expect(days.get("2026-06-01")).toMatchObject([{ kind: "optional", instead: true }]);
});

test("a day off that only some regions move names them", () => {
  const rule = { observed: "2026-12-07", free: true, optional: false, regions: ["AN", "MD"] };
  const days = markedDays([holiday("2026-12-06", { exceptions: [rule] })]);
  expect(days.get("2026-12-07")).toMatchObject([{ instead: true, regions: ["AN", "MD"] }]);
  // The regions where it is only mandatory do not mark another day.
  const mandatory = { ...rule, observed: "2026-04-06" };
  expect(
    markedDays([holiday("2026-04-06", { optional: true, exceptions: [mandatory] })]).size,
  ).toBe(1);
});

test("a day has the look of its strongest holiday, and counts once", () => {
  const all = [
    holiday("2026-05-14", { optional: true }),
    holiday("2026-05-14", { name: "other" }),
    holiday("2026-05-24", { free: false }),
    holiday("2026-06-10", { regions: ["973"] }),
    holiday("2026-07-14", { optional: true }),
  ];
  const days = markedDays(all);
  expect(kindOfDay(days.get("2026-05-14")!)).toBe("mandatory");
  expect(kindOfDay(days.get("2026-05-24")!)).toBe("worked");
  expect(countDaysOff(all)).toEqual({ mandatory: 1, optional: 1 });
  expect(firstDayOff(days, "2026-05-15", "2026-12-31")).toBe("2026-06-10");
  expect(firstDayOff(days, "2026-07-15", "2026-12-31")).toBeUndefined();
});

test("the keys stay within the year", () => {
  expect(dayFrom("2026-01-01", "ArrowLeft")).toBe("2026-01-01");
  expect(dayFrom("2026-12-28", "ArrowDown")).toBe("2026-12-28");
  expect(dayFrom("2026-02-28", "ArrowRight")).toBe("2026-03-01");
  expect(dayFrom("2028-01-31", "PageDown")).toBe("2028-02-29");
  expect(dayFrom("2026-12-31", "PageDown")).toBe("2026-12-31");
  expect(dayFrom("2026-04-12", "Home")).toBe("2026-04-01");
  expect(dayFrom("2026-04-12", "a")).toBeUndefined();
});

test("the months start on the right weekday", () => {
  expect(lastOfMonth(2028, 2)).toBe("2028-02-29");
  // 1 April 2026 is a Wednesday.
  expect(placesBefore(2026, 4, 1)).toBe(2);
  expect(placesBefore(2026, 4, 7)).toBe(3);
});
