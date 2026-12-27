import { perCulture, t } from "../i18n/index.ts";

const time = perCulture((of) => new Intl.DateTimeFormat(of, { hour: "2-digit", minute: "2-digit" }));
const day = perCulture((of) => new Intl.DateTimeFormat(of, { day: "numeric", month: "long" }));
const dayAndYear = perCulture((of) => new Intl.DateTimeFormat(of, { dateStyle: "long" }));
const regions = perCulture((of) => new Intl.DisplayNames(of, { type: "region" }));
const lists = perCulture((of) => new Intl.ListFormat(of));

/** « Aujourd'hui, 09:12 », « 23 décembre, 15:40 »… */
export function moment(iso: string, now = new Date()): string {
  const date = new Date(iso);
  const elapsed = now.getTime() - date.getTime();
  if (elapsed >= 0 && elapsed < 60_000) return t.common.justNow;
  const yesterday = new Date(now);
  yesterday.setDate(now.getDate() - 1);
  const when =
    date.toDateString() === now.toDateString()
      ? t.common.today
      : date.toDateString() === yesterday.toDateString()
        ? t.common.yesterday
        : (date.getFullYear() === now.getFullYear() ? day() : dayAndYear()).format(date);
  return `${when}, ${time().format(date)}`;
}

/** A calendar date, the same in every time zone. */
export function calendarDate(date: string): string {
  const [year, month, day] = date.split("-").map(Number);
  return dayAndYear().format(new Date(year!, month! - 1, day));
}

/** « Alice, Bruno et Chloé ». */
export function list(names: string[]): string {
  return lists().format(names);
}

export function country(code: string): string {
  try {
    return regions().of(code) ?? code;
  } catch {
    return code;
  }
}

// Regions of the standard that are not countries.
const NOT_COUNTRIES = new Set("AC CP CQ DG EA EU EZ IC QO TA UN XA XB ZZ".split(" "));

/** Every country, sorted by name. */
export const countries = perCulture((of) => {
  const letters = Array.from({ length: 26 }, (_, i) => String.fromCharCode(65 + i));
  return letters
    .flatMap((first) => letters.map((second) => first + second))
    .filter(
      (code) =>
        !NOT_COUNTRIES.has(code) &&
        country(code) !== code &&
        // Former codes, such as DD, are replaced by the current one.
        Intl.getCanonicalLocales(`und-${code}`)[0] === `und-${code}`,
    )
    .map((code) => ({ value: code, label: country(code) }))
    .sort((a, b) => a.label.localeCompare(b.label, of));
});
