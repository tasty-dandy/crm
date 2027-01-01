import { expect, test } from "vitest";
import { mayReload } from "./outdated.tsx";

test("a page reloads by itself once, not in circles", () => {
  const kept = new Map<string, string>();
  const memory = {
    getItem: (key: string) => kept.get(key) ?? null,
    setItem: (key: string, value: string) => void kept.set(key, value),
  };
  const now = 1_800_000_000_000;
  expect(mayReload(memory, now)).toBe(true);
  expect(mayReload(memory, now + 5_000)).toBe(false);
  expect(mayReload(memory, now + 120_000)).toBe(true);
});

test("without any memory, it never does", () => {
  const closed = () => {
    throw new Error("denied");
  };
  expect(mayReload({ getItem: closed, setItem: closed }, 1)).toBe(false);
});
