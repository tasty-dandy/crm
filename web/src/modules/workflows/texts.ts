/** A text with holes while someone composes it: what is typed on both sides of each hole. */
import type { PresetFill } from "../../api/types/PresetFill.ts";
import type { ServiceField } from "../../api/types/ServiceField.ts";
import type { TextHole } from "../../api/types/TextHole.ts";
import type { TextLook } from "../../api/types/TextLook.ts";
import type { TextPart } from "../../api/types/TextPart.ts";

export interface Spread {
  /** One more than the holes: before each of them, and after the last one. */
  typed: string[];
  holes: TextHole[];
}

/** Where the cursor is in what is typed: which of them, and what is selected there. */
export interface Caret {
  place: number;
  from: number;
  to: number;
}

export function spread(parts: TextPart[]): Spread {
  const [typed, holes]: [string[], TextHole[]] = [[""], []];
  for (const part of parts) {
    if ("text" in part) {
      typed.push(typed.pop()! + part.text);
    } else {
      holes.push(part.hole);
      typed.push("");
    }
  }
  return { typed, holes };
}

/** As the server keeps them: nothing is there for a side where nobody typed. */
export function gathered({ typed, holes }: Spread): TextPart[] {
  return typed.flatMap((text, place): TextPart[] => {
    const hole = holes[place];
    return [...(text ? [{ text }] : []), ...(hole ? [{ hole }] : [])];
  });
}

/** Rank of a hole among the parts: the server names it so. */
export const rankOf = ({ typed }: Spread, hole: number): number =>
  hole + typed.slice(0, hole + 1).filter(Boolean).length;

export const withTyped = (all: Spread, place: number, text: string): Spread => ({
  ...all,
  // A text is a single line.
  typed: all.typed.with(place, text.replace(/\s*[\r\n]+\s*/g, " ")),
});

/** Puts a hole instead of what is selected. */
export function withHole({ typed, holes }: Spread, { place, from, to }: Caret, hole: TextHole): Spread {
  const text = typed[place] ?? "";
  return {
    typed: typed.toSpliced(place, 1, text.slice(0, from), text.slice(to)),
    holes: holes.toSpliced(place, 0, hole),
  };
}

export const changedHole = (all: Spread, place: number, more: Partial<TextHole>): Spread => ({
  ...all,
  holes: all.holes.map((hole, rank) => (rank === place ? { ...hole, ...more } : hole)),
});

export const withoutHole = ({ typed, holes }: Spread, place: number): Spread => ({
  typed: typed.toSpliced(place, 2, typed[place]! + typed[place + 1]!),
  holes: holes.toSpliced(place, 1),
});

/** How an information can be written. The server checks the same. */
export function looksOf(type: ServiceField["type"]): TextLook[] {
  switch (type) {
    case "date":
      return ["short_date", "long_date"];
    case "number":
      return ["as_is", "amount"];
    default:
      return ["as_is", "uppercase"];
  }
}

export const isBlank = (parts: TextPart[]): boolean =>
  parts.every((part) => "text" in part && !part.text.trim());

/** What is always the same in it: « Livrer … ». */
export const outline = (parts: TextPart[]): string =>
  parts.map((part) => ("text" in part ? part.text : "…")).join("").trim();

type Texts = Extract<PresetFill, { mode: "text" | "cases" }>;

export const isComposed = (fill: PresetFill | undefined): fill is Texts =>
  fill?.mode === "text" || fill?.mode === "cases";

/** A case whose guard is not chosen yet cannot be tried. */
export const canTry = (fill: Texts): boolean =>
  fill.mode === "text" ? !isBlank(fill.text) : fill.cases.every(({ guard }) => guard);
