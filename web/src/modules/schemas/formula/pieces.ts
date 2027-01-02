/** A formula, made with buttons: what each of them changes in it. */
import type { Numbering } from "../../../api/types/Numbering.ts";
import type { Field } from "../../../api/types/Field.ts";
import type { FieldType } from "../../../api/types/FieldType.ts";
import type { FormulaFunctionName } from "../../../api/types/FormulaFunctionName.ts";
import type { FormulaPiece } from "../../../api/types/FormulaPiece.ts";
import type { FormulaSign } from "../../../api/types/FormulaSign.ts";
import type { Value } from "../../../property-grid/index.ts";

/** How a field is filled in, in the property grid. */
export interface Filling {
  filled_by: "hand" | "formula" | "number";
  formula: FormulaPiece[];
  numbering: NumberingDraft;
}

/** What a field is numbered with, as typed. What is left empty is as usual. */
export type NumberingDraft = { [Part in keyof Numbering]: Value };

const USUAL: NumberingDraft = { counter: null, digits: null, start: null, rule: null };

export const BY_HAND: Filling = { filled_by: "hand", formula: [], numbering: USUAL };

export const isCalculated = ({ formula }: Pick<Field, "formula">) => formula !== null;

/** Nobody types its value: the CRM gives it. */
export const isGiven = (field: Pick<Field, "formula" | "numbering">) =>
  isCalculated(field) || field.numbering !== null;

export function fillingOf({ formula, numbering }: Pick<Field, "formula" | "numbering">): Filling {
  if (formula) return { ...BY_HAND, filled_by: "formula", formula };
  return numbering ? { ...BY_HAND, filled_by: "number", numbering } : BY_HAND;
}

const CALCULATED: FieldType[] = ["text", "number", "date", "boolean"];

/** Whether what is typed is a field that nobody fills in. */
export const isFormula = ({ type, filled_by }: { type: FieldType; filled_by: Filling["filled_by"] }) =>
  filled_by === "formula" && CALCULATED.includes(type);

/** Whether what is typed is a field that the CRM gives a number. */
export const isNumbered = ({ type, filled_by }: { type: FieldType; filled_by: Filling["filled_by"] }) =>
  filled_by === "number" && type === "text";

const NUMBERING = "numbering.";

/** What changes with this property. `null` when it is not about it. */
export function changedFilling(now: Filling, key: string, value: Value): Partial<Filling> | null {
  if (key.startsWith(NUMBERING)) {
    return { numbering: { ...now.numbering, [key.slice(NUMBERING.length)]: value } };
  }
  if (key !== "filled_by") return null;
  return { filled_by: value === "formula" || value === "number" ? value : "hand" };
}

/** Only a text is a number of the CRM. */
export const fillingFor = (type: FieldType, { filled_by }: Filling): Partial<Filling> =>
  filled_by === "number" && type !== "text" ? { filled_by: "hand" } : {};

export const sameFilling = (one: Filling, other: Filling) =>
  one.filled_by === other.filled_by &&
  (one.filled_by !== "formula" || JSON.stringify(one.formula) === JSON.stringify(other.formula)) &&
  (one.filled_by !== "number" || JSON.stringify(one.numbering) === JSON.stringify(other.numbering));

/** Where a sequence of pieces is, from the formula: `[0, "then"]`, `[2, "of", 1]`. */
export type Path = (string | number)[];

/** The same in the words of the server: `formula[0].then`. */
export const pathText = (path: Path) =>
  path.reduce<string>(
    (text, step) => text + (typeof step === "number" ? `[${step}]` : `.${step}`),
    "formula",
  );

/** The pieces that are there: none where there is no such place. */
export function piecesAt(formula: FormulaPiece[], path: Path): FormulaPiece[] {
  let found: unknown = formula;
  for (const step of path) {
    found = (found as Record<string | number, unknown> | undefined)?.[step];
  }
  return Array.isArray(found) ? (found as FormulaPiece[]) : [];
}

function changed<Of>(of: Of, path: Path, to: (found: unknown) => unknown): Of {
  const [step, ...rest] = path;
  if (step === undefined) return to(of) as Of;
  const inside = (of as Record<string | number, unknown>)[step];
  const next = changed(inside, rest, to);
  if (Array.isArray(of)) return of.with(step as number, next) as Of;
  return { ...of, [step]: next };
}

/** The formula, once the pieces that are there change. */
export const withPieces = (
  formula: FormulaPiece[],
  path: Path,
  to: (pieces: FormulaPiece[]) => FormulaPiece[],
): FormulaPiece[] => changed(formula, path, (found) => to(found as FormulaPiece[]));

export const withPiece = (formula: FormulaPiece[], path: Path, rank: number, piece: FormulaPiece) =>
  withPieces(formula, path, (pieces) => pieces.with(rank, piece));

/** Where the next piece goes: before this rank. */
export interface Cursor {
  path: Path;
  rank: number;
}

/** In the sequence itself, or in one that one of its pieces holds. */
export const isIn = (path: Path, { path: at }: Cursor) =>
  path.length === at.length && path.every((step, index) => step === at[index]);

export const added = (formula: FormulaPiece[], { path, rank }: Cursor, piece: FormulaPiece) =>
  withPieces(formula, path, (pieces) => pieces.toSpliced(rank, 0, piece));

/** Without the piece that is just before. */
export const removed = (formula: FormulaPiece[], { path, rank }: Cursor) =>
  withPieces(formula, path, (pieces) => pieces.toSpliced(rank - 1, 1));

/** The piece that is just before goes one further, or comes one back. */
export function moved(formula: FormulaPiece[], { path, rank }: Cursor, by: 1 | -1) {
  return withPieces(formula, path, (pieces) => {
    const piece = pieces[rank - 1]!;
    return pieces.toSpliced(rank - 1, 1).toSpliced(rank - 1 + by, 0, piece);
  });
}

/** Where to go on once this piece is added: in what it holds, if it holds something. */
export function after(piece: FormulaPiece, { path, rank }: Cursor): Cursor {
  if (piece.kind === "if") return { path: [...path, rank, "when", "left"], rank: 0 };
  if (piece.kind === "function") return { path: [...path, rank, "of", 0], rank: 0 };
  return { path, rank: rank + 1 };
}

/** How many values it takes at first. */
const TAKES: Record<FormulaFunctionName, number> = {
  round: 2,
  smallest: 2,
  largest: 2,
  join: 2,
  add_days: 2,
  add_months: 2,
  days_between: 2,
};

export const FUNCTIONS = Object.keys(TAKES) as FormulaFunctionName[];

/** Those that take as many values as one wants. */
export const takesMore = (name: FormulaFunctionName) =>
  name === "smallest" || name === "largest" || name === "join";

export function functionPiece(name: FormulaFunctionName): FormulaPiece {
  const of: FormulaPiece[][] = Array.from({ length: TAKES[name] }, () => []);
  // Two decimals, as for a price.
  if (name === "round") of[1] = [{ kind: "number", value: "2" }];
  return { kind: "function", name, of };
}

export const choicePiece = (): FormulaPiece => ({
  kind: "if",
  when: { kind: "compare", left: [], is: "is", right: [] },
  // The server calls it so, and nobody awaits it.
  // oxlint-disable-next-line unicorn/no-thenable
  then: [],
  otherwise: [],
});

export const SIGNS: Record<FormulaSign, string> = { times: "×", divided: "÷", plus: "+", minus: "−" };

/** What a number is typed as, for the server: a point, and no space. */
export const numberTyped = (text: string) => text.replace(/[\s'’]/g, "").replace(",", ".");
