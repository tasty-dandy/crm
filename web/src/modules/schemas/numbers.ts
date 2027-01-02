import { culture, languageOf, perCulture } from "../../i18n/index.ts";

export const decimal = perCulture(
  (of) =>
    new Intl.NumberFormat(of).formatToParts(1.5).find(({ type }) => type === "decimal")!.value,
);

/** The sign people may type between thousands. In French, only spaces. */
function grouping(): string | null {
  if (decimal() === ".") return ",";
  return languageOf(culture) === "fr" ? null : ".";
}

/** To be changed: without any separator but the decimal one. */
export function typedNumber(value: number): string {
  return String(value).replace(".", decimal());
}

/** A number as people of this culture write it, or null if it could mean something else. */
export function readNumber(text: string): number | null {
  let plain = text.replace(/[\s'’]/g, "");
  const group = grouping();
  if (group && plain.includes(group)) {
    const grouped = group === "," ? /^[-+]?\d{1,3}(,\d{3})+(\.\d*)?$/ : /^[-+]?\d{1,3}(\.\d{3})+(,\d*)?$/;
    if (grouped.test(plain)) plain = plain.replaceAll(group, "");
    // « 12.5 » typed by a German can only be a decimal.
    else if (plain.includes(decimal())) return null;
  }
  const value = Number(plain.replace(",", "."));
  return plain !== "" && Number.isFinite(value) ? value : null;
}
