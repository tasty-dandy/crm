import { expect, test } from "vitest";
import { moment, size } from "./format.ts";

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
