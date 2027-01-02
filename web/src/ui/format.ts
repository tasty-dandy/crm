import { culture, languageOf, perCulture, t } from "../i18n/index.ts";
import { capital } from "../i18n/words.ts";

const time = perCulture((of) => new Intl.DateTimeFormat(of, { hour: "2-digit", minute: "2-digit" }));
const preciseTime = perCulture((of) => new Intl.DateTimeFormat(of, { timeStyle: "medium" }));
const day = perCulture((of) => new Intl.DateTimeFormat(of, { day: "numeric", month: "long" }));
const dayAndYear = perCulture((of) => new Intl.DateTimeFormat(of, { dateStyle: "long" }));
const weekdayAndDay = perCulture(
  (of) => new Intl.DateTimeFormat(of, { weekday: "long", day: "numeric", month: "long" }),
);
const monthNames = perCulture((of) => new Intl.DateTimeFormat(of, { month: "long" }));
const letters = perCulture((of) => new Intl.DateTimeFormat(of, { weekday: "narrow" }));
const wholeDay = perCulture((of) => new Intl.DateTimeFormat(of, { dateStyle: "full" }));
const monthAndYear = perCulture(
  (of) => new Intl.DateTimeFormat(of, { month: "long", year: "numeric" }),
);
const durations = perCulture((of) => {
  const format = (unit: string) =>
    new Intl.NumberFormat(of, { style: "unit", unit, unitDisplay: "long" });
  return { year: format("year"), month: format("month"), day: format("day") };
});
const relative = perCulture((of) => new Intl.RelativeTimeFormat(of, { numeric: "auto" }));
const short = perCulture((of) => {
  const format = (unit: string, unitDisplay: "short" | "long") =>
    new Intl.NumberFormat(of, { style: "unit", unit, unitDisplay });
  return { minute: format("minute", "short"), hour: format("hour", "short"), day: format("day", "long") };
});
const long = perCulture((of) => {
  const format = (unit: string) =>
    new Intl.NumberFormat(of, { style: "unit", unit, unitDisplay: "long" });
  return { minute: format("minute"), hour: format("hour"), day: format("day"), week: format("week") };
});
const lists = perCulture((of) => new Intl.ListFormat(of));

/** « aujourd'hui », « hier », « il y a 3 jours ». */
export const daysAgo = (days: number) => relative().format(-days, "day");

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

/** « aujourd'hui », « hier », then « 5 janvier » as `put` has it in the sentence. */
export function sinceDay(iso: string, put: (day: string) => string, now = new Date()): string {
  const start = (date: Date) => Date.UTC(date.getFullYear(), date.getMonth(), date.getDate());
  const days = (start(now) - start(new Date(iso))) / 86_400_000;
  return days > 1 ? put(dayOf(iso, now)) : daysAgo(Math.max(days, 0));
}

/** « 5 janvier », with the year if it is another one. */
export function dayOf(iso: string, now = new Date()): string {
  const date = new Date(iso);
  return (date.getFullYear() === now.getFullYear() ? day() : dayAndYear()).format(date);
}

/** « 5 janvier 2027 », whatever the year. */
export const dayAndYearOf = (iso: string) => dayAndYear().format(new Date(iso));

/** « lundi 1er juin »: French only says so of the first day, and Intl does not. */
const ordinal = (text: string) =>
  languageOf(culture) === "fr" ? text.replace(/ 1 (?=\p{L})/u, " 1er ") : text;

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

/** « 5 min », « 2 h » or « 3 jours » since a time. At least a minute. */
export function since(iso: string, now = new Date()): string {
  const minutes = Math.max(1, Math.floor((now.getTime() - new Date(iso).getTime()) / 60_000));
  const { minute, hour, day } = short();
  if (minutes < 60) return minute.format(minutes);
  return minutes < 24 * 60 ? hour.format(Math.floor(minutes / 60)) : day.format(Math.floor(minutes / (24 * 60)));
}

/** Until then, a day is told in hours and a month in days: « 2 jours » would hide a lot. */
const MANY_HOURS = 48;
const MANY_DAYS = 60;

/** « 36 heures », « 18 jours » or « 9 semaines », for a number of days. Never more than it is. */
export function lasting(days: number): string {
  // What is a whole number of hours may not be one exactly.
  const whole = (value: number) => Math.floor(value + 1e-6);
  const minutes = Math.max(days, 0) * 24 * 60;
  const { minute, hour, day, week } = long();
  if (minutes < 1) return t.workflows.stays.short;
  if (minutes < 60) return minute.format(whole(minutes));
  if (minutes < MANY_HOURS * 60) return hour.format(whole(minutes / 60));
  return days < MANY_DAYS ? day.format(whole(days)) : week.format(whole(days / 7));
}

/** « 7 jours », as someone typed it. */
export const inDays = (days: number) => long().day.format(days);

/** In days. */
export const between = (from: string, to: string | Date) =>
  (new Date(to).getTime() - new Date(from).getTime()) / 86_400_000;

/** « 14:05:12 ». */
export function preciseTimeOf(iso: string): string {
  return preciseTime().format(new Date(iso));
}

/** « mars 2023 ». */
export function monthOf(date: string): string {
  return monthAndYear().format(localDay(date));
}

/** « Lundi 28 décembre 2026 », for a calendar date. */
export function wholeDate(date: string): string {
  return capital(ordinal(wholeDay().format(localDay(date))));
}

/** « Demain, vendredi 1er janvier 2027 ». `today`: as the clocks of the same place show it. */
export function nearDate(date: string, today: string): string {
  const days = Math.round((localDay(date).getTime() - localDay(today).getTime()) / 86_400_000);
  const near = { [-1]: t.common.yesterday, 0: t.common.today, 1: t.coming.tomorrow }[days];
  return near ? t.coming.near(near, ordinal(wholeDay().format(localDay(date)))) : wholeDate(date);
}

/** « mercredi 14 juillet », when the year is known. */
export function weekdayAndDate(date: string): string {
  return ordinal(weekdayAndDay().format(localDay(date)));
}

/** « Avril ». `month`: from 1. */
export function monthName(month: number): string {
  return capital(monthNames().format(new Date(2026, month - 1)));
}

type WeekInfo = { firstDay: number };
/** Where weeks start: 1 for Monday to 7 for Sunday. Some browsers do not tell. */
export const firstWeekday = perCulture((of) => {
  const locale = new Intl.Locale(of) as { getWeekInfo?: () => WeekInfo; weekInfo?: WeekInfo };
  return (locale.getWeekInfo?.() ?? locale.weekInfo)?.firstDay ?? 1;
});

/** « L », « M »… from the first day of the week. */
export function weekdayLetters(): string[] {
  // 1 June 2026 is a Monday.
  return Array.from({ length: 7 }, (_, index) =>
    letters().format(new Date(2026, 5, firstWeekday() + index)),
  );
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

const megabytes = perCulture(
  (of) => new Intl.NumberFormat(of, { style: "unit", unit: "megabyte", maximumFractionDigits: 1 }),
);

/** « 1,2 Mo » or « 84 Ko », for a file. */
export function fileSize(bytes: number): string {
  return bytes >= 999.5e3 ? megabytes().format(bytes / 1e6) : sizes().kilobyte.format(Math.max(1, bytes / 1e3));
}

/** « hier », « 3 janvier ». */
export function dayNear(iso: string, now = new Date()): string {
  const midnight = (date: Date) => new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();
  const days = Math.round((midnight(now) - midnight(new Date(iso))) / 86_400_000);
  return days === 0 || days === 1 ? daysAgo(days) : dayOf(iso, now);
}

/** « Alice, Bruno et Chloé ». */
export function list(names: string[]): string {
  return lists().format(names);
}
