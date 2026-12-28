import { perCulture, t } from "../i18n/index.ts";

const time = perCulture((of) => new Intl.DateTimeFormat(of, { hour: "2-digit", minute: "2-digit" }));
const day = perCulture((of) => new Intl.DateTimeFormat(of, { day: "numeric", month: "long" }));
const dayAndYear = perCulture((of) => new Intl.DateTimeFormat(of, { dateStyle: "long" }));
const weekDay = perCulture(
  (of) => new Intl.DateTimeFormat(of, { weekday: "short", day: "numeric", month: "long" }),
);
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
  return dayAndYear().format(localDay(date));
}

/** « mer. 14 juillet », when the year is known. */
export function weekDate(date: string): string {
  return weekDay().format(localDay(date));
}

function localDay(date: string): Date {
  const [year, month, day] = date.split("-").map(Number);
  return new Date(year!, month! - 1, day);
}

/** « Alice, Bruno et Chloé ». */
export function list(names: string[]): string {
  return lists().format(names);
}
