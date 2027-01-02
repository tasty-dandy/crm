/** A formula in words. */
import type { FormulaChoices } from "../../../api/types/FormulaChoices.ts";
import type { FormulaField } from "../../../api/types/FormulaField.ts";
import type { FormulaPiece } from "../../../api/types/FormulaPiece.ts";
import type { JsonValue } from "../../../api/types/serde_json/JsonValue.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { number } from "../../../i18n/words.ts";
import { calendarDate } from "../../../ui/format.ts";
import { decimal } from "../numbers.ts";
import { SIGNS } from "./pieces.ts";

/** The name of a field, with the link that leads to it. */
export const fieldName = ({ link, labels, through }: FormulaField) =>
  link === null ? named(labels) : `${through ? named(through) : t.formulas.itsRecord} › ${named(labels)}`;

export function fieldOf(choices: FormulaChoices | undefined, piece: FormulaPiece) {
  if (piece.kind !== "field") return undefined;
  return choices?.fields.find(({ link, key }) => link === piece.link && key === piece.key);
}

/** The digits as they were typed: no rounding here. */
export const numberText = (value: string) => value.replace(".", decimal());

const day = (value: string) => (/^\d{4}-\d\d-\d\d$/.test(value) ? calendarDate(value) : value);

export function pieceText(piece: FormulaPiece, choices: FormulaChoices | undefined): string {
  const all = (pieces: FormulaPiece[]) => formulaText(pieces, choices) || "…";
  const texts = t.formulas;
  switch (piece.kind) {
    case "field": {
      const field = fieldOf(choices, piece);
      // Before they are read, or once it is not there any more.
      return field ? fieldName(field) : piece.key.replace(/^extended\./, "");
    }
    case "number":
      return numberText(piece.value);
    case "text":
      return texts.quoted(piece.value);
    case "date":
      return day(piece.value);
    case "today":
      return texts.today;
    case "yes_no":
      return piece.value ? t.common.yes : t.common.no;
    case "sign":
      return SIGNS[piece.sign];
    case "open":
      return "(";
    case "close":
      return ")";
    case "function":
      return `${texts.functions[piece.name]} (${piece.of.map(all).join(" ; ")})`;
    case "related": {
      // Told in the property grid, one line after the other.
      const source = choices?.related.find(({ from, link }) => from === piece.from && link === piece.link);
      return source ? named(source.labels) : piece.from;
    }
    case "if": {
      const { when } = piece;
      const guard = when.kind === "guard" && choices?.guards.find(({ key }) => key === when.guard);
      const condition =
        when.kind === "guard"
          ? texts.quoted(guard ? named(guard.labels) : when.guard)
          : [all(when.left), texts.comparisons[when.is], ...(isAlone(when.is) ? [] : [all(when.right)])].join(" ");
      return `${texts.if} ${condition}, ${texts.so} ${all(piece.then)}, ${texts.otherwise} ${all(piece.otherwise)}`;
    }
  }
}

/** It is compared to nothing. */
export const isAlone = (is: keyof typeof t.formulas.comparisons) => is === "empty" || is === "filled";

export const formulaText = (pieces: FormulaPiece[], choices: FormulaChoices | undefined) =>
  pieces.map((piece) => pieceText(piece, choices)).join(" ");

/** A value that a formula reads or gives. `null`: nothing. */
export function resultText(value: JsonValue, isDate: boolean): string {
  if (value === null) return t.formulas.nothing;
  if (typeof value === "boolean") return value ? t.common.yes : t.common.no;
  if (typeof value === "number") return number(value);
  return isDate ? day(String(value)) : String(value);
}
