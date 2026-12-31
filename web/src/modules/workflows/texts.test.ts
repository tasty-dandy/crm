import { describe, expect, it } from "vitest";
import type { TextPart } from "../../api/types/TextPart.ts";
import {
  canTry,
  changedHole,
  gathered,
  isBlank,
  looksOf,
  outline,
  rankOf,
  spread,
  withHole,
  withoutHole,
  withTyped,
} from "./texts.ts";

const hole = (source: string) => ({ source, look: "as_is" as const, otherwise: null });
const parts: TextPart[] = [
  { hole: hole("a") },
  { text: "chez " },
  { hole: hole("b") },
  { hole: hole("c") },
];

describe("a text with holes", () => {
  it("is the same once it is gathered again", () => {
    const all = spread(parts);
    expect(all.typed).toEqual(["", "chez ", "", ""]);
    expect(gathered(all)).toEqual(parts);
    expect(gathered(spread([]))).toEqual([]);
  });

  it("knows its holes as the server names them", () => {
    const all = spread(parts);
    expect(all.holes.map((_, place) => parts[rankOf(all, place)])).toEqual([
      parts[0],
      parts[2],
      parts[3],
    ]);
  });

  it("takes a hole where the cursor is, instead of what is selected", () => {
    const all = withHole(spread([{ text: "Livrer X demain" }]), { place: 0, from: 7, to: 8 }, hole("a"));
    expect(gathered(all)).toEqual([{ text: "Livrer " }, { hole: hole("a") }, { text: " demain" }]);
    expect(gathered(withoutHole(all, 0))).toEqual([{ text: "Livrer  demain" }]);
  });

  it("only changes the hole that is asked", () => {
    const all = changedHole(spread(parts), 1, { otherwise: "personne" });
    expect(all.holes.map(({ otherwise }) => otherwise)).toEqual([null, "personne", null]);
  });

  it("never takes what is typed for a hole, and stays on a line", () => {
    const all = withTyped(spread([]), 0, "{record.fields.name}\r\n {{x}}");
    expect(gathered(all)).toEqual([{ text: "{record.fields.name} {{x}}" }]);
  });

  it("is blank without any hole nor word", () => {
    expect(isBlank([{ text: "  " }])).toBe(true);
    expect(isBlank([{ hole: hole("a") }])).toBe(false);
    expect(outline([{ text: "Livrer " }, { hole: hole("a") }])).toBe("Livrer …");
  });

  it("offers what suits each kind of information", () => {
    expect(looksOf("date")).toEqual(["short_date", "long_date"]);
    expect(looksOf("number")).toEqual(["as_is", "amount"]);
    expect(looksOf("list")).toEqual(["as_is", "uppercase"]);
  });

  it("is only tried once each case has its guard", () => {
    const one = { guard: "client", text: parts };
    expect(canTry({ mode: "cases", cases: [one], otherwise: [] })).toBe(true);
    expect(canTry({ mode: "cases", cases: [one, { ...one, guard: "" }], otherwise: [] })).toBe(false);
    expect(canTry({ mode: "text", text: [] })).toBe(false);
  });
});
