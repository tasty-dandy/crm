const TIME = new Intl.DateTimeFormat("fr-FR", { hour: "2-digit", minute: "2-digit" });
const DAY = new Intl.DateTimeFormat("fr-FR", { day: "numeric", month: "long" });
const DAY_YEAR = new Intl.DateTimeFormat("fr-FR", { dateStyle: "long" });
const NUMBER = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 20 });
const COUNTRIES = new Intl.DisplayNames("fr-FR", { type: "region" });

/** « Aujourd'hui, 09:12 », « 23 décembre, 15:40 »… */
export function moment(iso: string, now = new Date()): string {
  const date = new Date(iso);
  const elapsed = now.getTime() - date.getTime();
  if (elapsed >= 0 && elapsed < 60_000) return "À l'instant";
  const yesterday = new Date(now);
  yesterday.setDate(now.getDate() - 1);
  const day =
    date.toDateString() === now.toDateString()
      ? "Aujourd'hui"
      : date.toDateString() === yesterday.toDateString()
        ? "Hier"
        : (date.getFullYear() === now.getFullYear() ? DAY : DAY_YEAR).format(date);
  return `${day}, ${TIME.format(date)}`;
}

/** A calendar date, the same in every time zone. */
export function calendarDate(date: string): string {
  const [year, month, day] = date.split("-").map(Number);
  return DAY_YEAR.format(new Date(year!, month! - 1, day));
}

export function number(value: number): string {
  return NUMBER.format(value);
}

export function country(code: string): string {
  try {
    return COUNTRIES.of(code) ?? code;
  } catch {
    return code;
  }
}

export function plural(count: number, one: string, many: string): string {
  return `${number(count)} ${count < 2 ? one : many}`;
}

// Regions of the standard that are not countries.
const NOT_COUNTRIES = new Set("AC CP CQ DG EA EU EZ IC QO TA UN XA XB ZZ".split(" "));

/** Every country, sorted by name. */
export function countries(): { value: string; label: string }[] {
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
    .sort((a, b) => a.label.localeCompare(b.label, "fr"));
}
