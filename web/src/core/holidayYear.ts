import type { Holiday } from "../api/types/Holiday.ts";
import type { RegionalRule } from "../api/types/RegionalRule.ts";

/** Whether people work on the day of a holiday, the strongest first. */
export const KINDS = ["mandatory", "optional", "worked"] as const;
export type HolidayKind = (typeof KINDS)[number];

export const kindOf = ({ free, optional }: Pick<Holiday, "free" | "optional">): HolidayKind =>
  !free ? "worked" : optional ? "optional" : "mandatory";

/** What a day has to do with a holiday. */
export interface HolidayMark {
  holiday: Holiday;
  kind: HolidayKind;
  /** The holiday is on another date: this is the day off given instead. */
  instead: boolean;
  /** The only regions concerned. None: the whole country. */
  regions: string[];
}

export type MarkedDays = ReadonlyMap<string, HolidayMark[]>;

/** The days that a calendar tells, by date: the holidays, and the days off that are moved. */
export function markedDays(holidays: Holiday[]): MarkedDays {
  const days = new Map<string, HolidayMark[]>();
  const add = (date: string, mark: HolidayMark) => {
    const marks = days.get(date);
    if (marks) marks.push(mark);
    else days.set(date, [mark]);
  };
  for (const holiday of holidays) {
    const mark = { holiday, kind: kindOf(holiday), regions: holiday.regions };
    add(holiday.date, { ...mark, instead: false });
    if (isMoved(holiday, holiday)) add(holiday.observed, { ...mark, instead: true });
    for (const rule of holiday.exceptions) {
      // The day off of the whole country already tells it.
      if (isMoved(rule, holiday) && !(holiday.free && rule.observed === holiday.observed)) {
        add(rule.observed, { holiday, kind: kindOf(rule), instead: true, regions: rule.regions });
      }
    }
  }
  return days;
}

export const isMoved = (rule: Pick<RegionalRule, "free" | "observed">, { date }: Holiday) =>
  rule.free && rule.observed !== date;

/** How a day looks: the strongest of what it marks. */
export const kindOfDay = (marks: HolidayMark[]) =>
  KINDS.find((kind) => marks.some((mark) => mark.kind === kind));

/** The days off of the whole country, each counted once. */
export function countDaysOff(holidays: Holiday[]): { mandatory: number; optional: number } {
  const days = new Map<string, HolidayKind>();
  for (const holiday of holidays) {
    if (!holiday.free || holiday.regions.length > 0) continue;
    if (days.get(holiday.observed) !== "mandatory") days.set(holiday.observed, kindOf(holiday));
  }
  const mandatory = [...days.values()].filter((kind) => kind === "mandatory").length;
  return { mandatory, optional: days.size - mandatory };
}

/** The first day off between two dates, both included. */
export function firstDayOff(days: MarkedDays, from: string, to: string): string | undefined {
  return [...days]
    .filter(([date, marks]) => date >= from && date <= to && kindOfDay(marks) !== "worked")
    .map(([date]) => date)
    .sort()[0];
}

const isoOf = (date: Date) => date.toISOString().slice(0, 10);

/** `month`: from 1. */
export const isoDate = (year: number, month: number, day: number) =>
  isoOf(new Date(Date.UTC(year, month - 1, day)));

export const lastOfMonth = (year: number, month: number) => isoDate(year, month + 1, 0);

/** Empty places before the first day of a month. `firstWeekday`: 1 for Monday to 7 for Sunday. */
export function placesBefore(year: number, month: number, firstWeekday: number): number {
  return (new Date(Date.UTC(year, month - 1, 1)).getUTCDay() - firstWeekday + 7) % 7;
}

/** The day that a key leads to, within the same year. */
export function dayFrom(date: string, key: string): string | undefined {
  const [year, month, day] = date.split("-").map(Number) as [number, number, number];
  const inMonth = (month: number) => {
    const last = lastOfMonth(year, month);
    const same = `${last.slice(0, 8)}${date.slice(8)}`;
    return same < last ? same : last;
  };
  const moves: Record<string, (() => string) | undefined> = {
    ArrowLeft: () => isoDate(year, month, day - 1),
    ArrowRight: () => isoDate(year, month, day + 1),
    ArrowUp: () => isoDate(year, month, day - 7),
    ArrowDown: () => isoDate(year, month, day + 7),
    PageUp: () => (month > 1 ? inMonth(month - 1) : date),
    PageDown: () => (month < 12 ? inMonth(month + 1) : date),
    Home: () => isoDate(year, month, 1),
    End: () => lastOfMonth(year, month),
  };
  const found = moves[key]?.();
  return found && (found.startsWith(date.slice(0, 4)) ? found : date);
}
