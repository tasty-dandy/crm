import { expect, test } from "vitest";
import type { HeldRows } from "../../api/types/HeldRows.ts";
import { heldText } from "./held.ts";

const rows = (fr: string, count: number, one: string | null = null): HeldRows => ({
  table: "m_sales.deal",
  labels: { fr },
  one: one ? { fr: one } : null,
  count,
});

test("what is kept is told in a sentence, one or several", () => {
  expect(heldText([rows("Opportunités", 240, "Opportunité"), rows("Lignes", 612)])).toBe(
    "240 opportunités et 612 lignes",
  );
  expect(heldText([rows("Opportunités", 1, "Opportunité"), rows("Lignes", 1)])).toBe(
    "1 opportunité et 1 ligne de « Lignes »",
  );
});
