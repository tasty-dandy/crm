import { expect, test } from "vitest";
import { load } from "../i18n/index.ts";
import { nearDate } from "../ui/format.ts";
import { byDay, isLate } from "./comingDays.ts";
import { todayIn } from "./timezones.ts";

const one = (id: string, leaves: string, timezone = "Europe/Paris") => ({
  id,
  due_at: leaves,
  leaves,
  timezone,
});

test("what leaves is told day by day, in the order in which it leaves", () => {
  const moved = one("b", "2027-01-04T09:00:00");
  const days = byDay([
    { items: [one("a", "2027-01-04T08:00:00"), moved] },
    { items: [moved, one("c", "2027-01-05T01:00:00", "Indian/Reunion"), one("d", "2027-01-04T23:00:00")] },
  ]);
  expect(days.map(({ day, events }) => [day, events.map(({ id }) => id).join("")])).toEqual([
    ["2027-01-04", "ab"],
    ["2027-01-05", "c"],
    ["2027-01-04", "d"],
  ]);
});

test("it is late once the CRM should have had it leave", () => {
  const now = new Date("2027-01-04T08:00:30Z");
  expect(isLate({ due_at: "2027-01-04T08:00:00Z" }, now)).toBe(false);
  expect(isLate({ due_at: "2027-01-04T07:55:00Z" }, now)).toBe(true);
});

test("a day close to today is told from it", async () => {
  await load("fr-FR");
  expect(nearDate("2027-01-01", "2026-12-31")).toBe("Demain, vendredi 1er janvier 2027");
  expect(nearDate("2026-12-31", "2026-12-31")).toBe("Aujourd'hui, jeudi 31 décembre 2026");
  expect(nearDate("2026-12-30", "2026-12-31")).toBe("Hier, mercredi 30 décembre 2026");
  expect(nearDate("2027-01-04", "2026-12-31")).toBe("Lundi 4 janvier 2027");
});

test("today is not the same everywhere", () => {
  const now = new Date("2026-12-31T21:00:00Z");
  expect(todayIn("Europe/Paris", now)).toBe("2026-12-31");
  expect(todayIn("Indian/Reunion", now)).toBe("2027-01-01");
});
