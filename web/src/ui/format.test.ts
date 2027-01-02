import { expect, test } from "vitest";
import { elapsed, firstWeekday, lasting, monthName, monthOf, moment, size, weekdayLetters, wholeDate } from "./format.ts";

test("recent times are told from today", () => {
  const now = new Date(2026, 0, 1, 12, 0);
  const at = (...parts: [number, number, number, number, number]) =>
    moment(new Date(...parts).toISOString(), now);
  expect(at(2026, 0, 1, 12, 0)).toBe("À l'instant");
  expect(at(2026, 0, 1, 9, 5)).toBe("Aujourd'hui, 09:05");
  expect(at(2025, 11, 31, 23, 50)).toBe("Hier, 23:50");
  expect(at(2025, 11, 23, 15, 40)).toBe("23 décembre 2025, 15:40");
});

test("sizes are told in the largest unit", () => {
  const plain = (bytes: number) => size(bytes).replace(/\s/g, " ");
  expect(plain(0)).toBe("0 ko");
  expect(plain(8_400_000)).toBe("8 Mo");
  expect(plain(999_900_000)).toBe("1 Go");
  expect(plain(2_440_000_000)).toBe("2,4 Go");
  expect(plain(1_500e9)).toBe("1 500 Go");
});

test("the time since a date is told in its largest unit", () => {
  const now = new Date(2026, 2, 10, 9);
  const since = (date: string) => elapsed(date, now)?.replace(/\s/g, " ");
  expect(since("2023-03-10")).toBe("3 ans");
  // The day before its birthday.
  expect(since("2023-03-11")).toBe("2 ans");
  expect(since("2025-12-31")).toBe("2 mois");
  expect(since("2026-03-09")).toBe("1 jour");
  expect(since("2026-03-10")).toBe("0 jour");
  expect(elapsed("2026-03-11", now)).toBeNull();
  expect(monthOf("2023-03-10")).toBe("mars 2023");
});

test("a calendar has the words and the weeks of the culture", () => {
  expect(wholeDate("2026-04-06")).toBe("Lundi 6 avril 2026");
  expect(wholeDate("2026-06-01")).toBe("Lundi 1er juin 2026");
  expect(monthName(12)).toBe("Décembre");
  expect(firstWeekday()).toBe(1);
  expect(weekdayLetters().join("")).toBe("LMMJVSD");
});

test("how long something lasts is told in a single unit", () => {
  const told = (days: number) => lasting(days).replace(/\s/g, " ");
  expect(told(0)).toBe("moins d'une minute");
  expect(told(5 / 1440)).toBe("5 minutes");
  expect(told(3 / 24)).toBe("3 heures");
  expect(told(1.5)).toBe("36 heures");
  expect(told(2)).toBe("2 jours");
  expect(told(18.9)).toBe("18 jours");
  expect(told(65)).toBe("9 semaines");
});
