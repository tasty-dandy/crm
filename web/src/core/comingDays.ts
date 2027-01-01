/** What will leave by itself, day by day. */
import type { ComingEvent } from "../api/types/ComingEvent.ts";

type Departure = Pick<ComingEvent, "id" | "due_at" | "leaves" | "timezone">;

export interface ComingDay<Event> {
  /** « 2027-01-04 », where the first one leaves. */
  day: string;
  timezone: string;
  events: Event[];
}

/**
 * In the order in which they leave. The day is the one of the place of each: near midnight, two
 * places can be on two days, and a day can then come back.
 */
export function byDay<Event extends Departure>(
  pages: { items: Event[] }[],
): ComingDay<Event>[] {
  const days: ComingDay<Event>[] = [];
  const known = new Set<string>();
  for (const event of pages.flatMap(({ items }) => items)) {
    // One that moved between two pages is on both.
    if (known.has(event.id)) continue;
    known.add(event.id);
    const day = event.leaves.slice(0, 10);
    if (days.at(-1)?.day === day) days.at(-1)!.events.push(event);
    else days.push({ day, timezone: event.timezone, events: [event] });
  }
  return days;
}

/** Everything leaves a few seconds after its time. */
const USUAL = 60_000;

/** The CRM was stopped, or the settings are being changed. */
export const isLate = ({ due_at }: Pick<Departure, "due_at">, now: Date) =>
  now.getTime() - Date.parse(due_at) > USUAL;
