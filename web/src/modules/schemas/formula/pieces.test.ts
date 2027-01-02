import { describe, expect, test } from "vitest";
import type { FormulaPiece } from "../../../api/types/FormulaPiece.ts";
import {
  added,
  after,
  BY_HAND,
  changedFilling,
  choicePiece,
  fillingFor,
  fillingOf,
  formulaOf,
  functionPiece,
  gatheringOf,
  isFormula,
  isNumbered,
  moved,
  numberTyped,
  pathText,
  piecesAt,
  removed,
  sameFilling,
  type Cursor,
} from "./pieces.ts";

const field = (key: string): FormulaPiece => ({ kind: "field", link: null, key, empty_is_zero: false });
const times: FormulaPiece = { kind: "sign", sign: "times" };
const START: Cursor = { path: [], rank: 0 };

describe("a formula made with buttons", () => {
  test("each piece comes after the one before", () => {
    let formula: FormulaPiece[] = [];
    let cursor = START;
    for (const piece of [field("quantity"), times, field("price")]) {
      formula = added(formula, cursor, piece);
      cursor = after(piece, cursor);
    }
    expect(formula).toEqual([field("quantity"), times, field("price")]);
    expect(moved(formula, { path: [], rank: 1 }, 1)).toEqual([times, field("quantity"), field("price")]);
    expect(moved(formula, { path: [], rank: 3 }, -1)).toEqual([field("quantity"), field("price"), times]);
    expect(removed(formula, { path: [], rank: 2 })).toEqual([field("quantity"), field("price")]);
  });

  test("what a piece holds is filled in first, and the rest does not move", () => {
    const choice = choicePiece();
    const formula = added([field("price"), times], { path: [], rank: 2 }, choice);
    const cursor = after(choice, { path: [], rank: 2 });
    expect(pathText(cursor.path)).toBe("formula[2].when.left");
    const filled = added(formula, cursor, field("size"));
    expect(piecesAt(filled, cursor.path)).toEqual([field("size")]);
    expect(filled.slice(0, 2)).toEqual(formula.slice(0, 2));
    expect(piecesAt(formula, cursor.path)).toEqual([]);
    const round = functionPiece("round");
    const inside = after(round, { path: [2, "then"], rank: 0 });
    expect(pathText(inside.path)).toBe("formula[2].then[0].of[0]");
    const deep = added(added(filled, { path: [2, "then"], rank: 0 }, round), inside, field("rate"));
    expect(piecesAt(deep, inside.path)).toEqual([field("rate")]);
  });

  test("a place that is no longer there is empty", () => {
    expect(piecesAt([field("price")], [3, "then"])).toEqual([]);
  });

  test("a number is sent with a point", () => {
    expect(numberTyped("1 250,5")).toBe("1250.5");
  });

  test("by hand, what the formula was does not count", () => {
    const hand = { ...BY_HAND, type: "number" } as const;
    expect(sameFilling(hand, { ...hand, formula: [field("price")] })).toBe(true);
    const formula = { ...hand, filled_by: "formula" } as const;
    expect(sameFilling(formula, { ...formula, formula: [times] })).toBe(false);
    expect(isFormula({ type: "link", filled_by: "formula" })).toBe(false);
  });

  test("only a text is numbered, and what it counts from is kept as typed", () => {
    const numbered = { ...BY_HAND, ...changedFilling(BY_HAND, "filled_by", "number"), type: "text" } as const;
    expect(isNumbered(numbered)).toBe(true);
    expect(isNumbered({ ...numbered, type: "date" })).toBe(false);
    expect(fillingFor("date", numbered)).toEqual({ filled_by: "hand" });
    expect(fillingFor("text", numbered)).toEqual({});
    const from = { ...numbered, ...changedFilling(numbered, "numbering.start", 4000) };
    expect(from.numbering).toMatchObject({ start: 4000, counter: null });
    expect(sameFilling(numbered, from)).toBe(false);
    expect(changedFilling(numbered, "required", true)).toBeNull();
  });
});

describe("what comes from the records that lead there", () => {
  const related: FormulaPiece = {
    kind: "related",
    from: "m_sales.order",
    link: "extended.account",
    guard: "delivered",
    gathering: "sum",
    of: "extended.total",
  };

  test("the lines of the grid tell the same formula", () => {
    const draft = { ...fillingOf({ formula: [related], numbering: null }), type: "number" } as const;
    expect(draft.gathered_from).toBe("m_sales.order:extended.account");
    expect(formulaOf(draft)).toEqual([related]);
    expect(formulaOf({ ...draft, gathering: "count" })).toEqual([{ ...related, gathering: "count", of: null }]);
  });

  test("other records have other guards and other fields", () => {
    expect(changedFilling(BY_HAND, "gathered_from", "contacts:extended.account")).toEqual({
      gathered_from: "contacts:extended.account",
      gathered_guard: "",
      gathered_of: "",
    });
  });

  test("a date is not added up, and a text comes from nowhere", () => {
    expect(gatheringOf({ type: "date", gathering: "sum" })).toBe("first");
    expect(isFormula({ type: "text", filled_by: "related" })).toBe(false);
  });
});
