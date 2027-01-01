/** What came of a message that someone had done again, or gave up. */
import type { Blockage } from "../api/types/Blockage.ts";
import type { MessageQueue } from "../api/types/MessageQueue.ts";
import { t } from "../i18n/index.ts";
import { dayOf, preciseTimeOf, timeOf } from "../ui/format.ts";

/**
 * « de 10:00 », to name a message. With its day if it is not today, and its seconds if another
 * one of these came in the same minute.
 */
export function whenOf(all: { received_at: string }[], now = new Date()): (iso: string) => string {
  const minutes = new Map<string, number>();
  const minuteOf = (iso: string) => Math.floor(new Date(iso).getTime() / 60_000).toString();
  for (const { received_at } of all) {
    minutes.set(minuteOf(received_at), (minutes.get(minuteOf(received_at)) ?? 0) + 1);
  }
  return (iso) => {
    const time = (minutes.get(minuteOf(iso)) ?? 0) > 1 ? preciseTimeOf(iso) : timeOf(iso);
    const isToday = new Date(iso).toDateString() === now.toDateString();
    return isToday ? t.blockages.at(time) : t.blockages.on(dayOf(iso, now), time);
  };
}

/** Whether nothing waits for it: nobody knows which record it is about. */
export const isApart = ({ object }: Pick<Blockage, "object">) => object === null;

/** What someone asked for, as the messages were then. */
export interface AskedFor {
  id: string;
  what: "replay" | "abandon";
  /** Those that could go on. */
  frees: number;
  next: string[];
  /** When the server had it. */
  at: number;
}

export type Outcome =
  | { is: "busy" }
  | { is: "failed" }
  /** `followed`: how many went on after it, when all did. */
  | { is: "done"; nothing: boolean; followed: number }
  | { is: "stopped"; on: string; waiting: number };

/** What came of it, once all that could be done is. `read`: when the messages were. */
export function outcomeOf(
  { id, what, frees, next, at: since }: AskedFor,
  { messages, newer }: MessageQueue,
  read: number,
): Outcome {
  // As they were before it: one in error says nothing of what was just asked for.
  if (read <= since) return { is: "busy" };
  const at = messages.findIndex((one) => one.id === id);
  const asked = messages[at];
  if (!asked || asked.state === "processing" || asked.state === "waiting") return { is: "busy" };
  if (asked.state === "error") return what === "replay" ? { is: "failed" } : { is: "busy" };
  const after = messages.slice(at + 1);
  const error = after.find(({ state }) => state === "error");
  if (error) {
    const waiting = after.filter(({ state }) => state === "waiting").length + newer;
    return { is: "stopped", on: error.received_at, waiting };
  }
  const left = after.some((one) => one.state === "processing" && next.includes(one.id));
  if (left || newer > 0) return { is: "busy" };
  return { is: "done", nothing: asked.state === "nothing", followed: frees };
}
