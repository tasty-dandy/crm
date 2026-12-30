import { perCulture, t } from "../i18n/index.ts";
import { capital } from "../i18n/words.ts";

const time = perCulture((of) => new Intl.DateTimeFormat(of, { hour: "2-digit", minute: "2-digit" }));
const day = perCulture((of) => new Intl.DateTimeFormat(of, { day: "numeric", month: "long" }));
const dayAndYear = perCulture((of) => new Intl.DateTimeFormat(of, { dateStyle: "long" }));
const weekDay = perCulture(
  (of) => new Intl.DateTimeFormat(of, { weekday: "short", day: "numeric", month: "long" }),
);
const wholeDay = perCulture((of) => new Intl.DateTimeFormat(of, { dateStyle: "full" }));
const monthAndYear = perCulture(
  (of) => new Intl.DateTimeFormat(of, { month: "long", year: "numeric" }),
);
const durations = perCulture((of) => {
  const format = (unit: string) =>
    new Intl.NumberFormat(of, { style: "unit", unit, unitDisplay: "long" });
  return { year: format("year"), month: format("month"), day: format("day") };
});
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
        : dayOf(iso, now);
  return `${when}, ${time().format(date)}`;
}

/** « 5 janvier », with the year if it is another one. */
export function dayOf(iso: string, now = new Date()): string {
  const date = new Date(iso);
  return (date.getFullYear() === now.getFullYear() ? day() : dayAndYear()).format(date);
}

/** « Lundi 28 décembre 2026 ». */
export function wholeDayOf(iso: string): string {
  return capital(wholeDay().format(new Date(iso)));
}

/** « 14:05 ». */
export function timeOf(iso: string): string {
  return time().format(new Date(iso));
}

/** A calendar date, the same in every time zone. */
export function calendarDate(date: string): string {
  return dayAndYear().format(localDay(date));
}

/** « 3 ans », « 5 mois » or « 12 jours » since a calendar date. `null` if it is to come. */
export function elapsed(date: string, now = new Date()): string | null {
  const start = localDay(date);
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  if (start > today) return null;
  const notYet = today.getDate() < start.getDate() ? 1 : 0;
  const months =
    (today.getFullYear() - start.getFullYear()) * 12 + today.getMonth() - start.getMonth() - notYet;
  const { year, month, day } = durations();
  if (months >= 12) return year.format(Math.floor(months / 12));
  if (months >= 1) return month.format(months);
  return day.format(Math.round((today.getTime() - start.getTime()) / 86_400_000));
}

/** « mars 2023 ». */
export function monthOf(date: string): string {
  return monthAndYear().format(localDay(date));
}

/** « mer. 14 juillet », when the year is known. */
export function weekDate(date: string): string {
  return weekDay().format(localDay(date));
}

function localDay(date: string): Date {
  const [year, month, day] = date.split("-").map(Number);
  return new Date(year!, month! - 1, day);
}

const sizes = perCulture((of) => {
  const format = (unit: string, digits: number) =>
    new Intl.NumberFormat(of, { style: "unit", unit, maximumFractionDigits: digits });
  return {
    kilobyte: format("kilobyte", 0),
    megabyte: format("megabyte", 0),
    gigabyte: format("gigabyte", 1),
  };
});

/** « 2,4 Go », as disks are sold: a gigabyte is a billion bytes. */
export function size(bytes: number): string {
  const { kilobyte, megabyte, gigabyte } = sizes();
  if (bytes >= 999.5e6) return gigabyte.format(bytes / 1e9);
  return bytes >= 999.5e3 ? megabyte.format(bytes / 1e6) : kilobyte.format(bytes / 1e3);
}

/** « Alice, Bruno et Chloé ». */
export function list(names: string[]): string {
  return lists().format(names);
}
