/** What was changed on a screen since it was last saved, to undo it and to put it back. */
import type { Draft } from "./draft.ts";
import type { PageDraft } from "./pageDraft.ts";

/** All that « Enregistrer » would send. */
export interface Moment {
  draft: Draft;
  page: PageDraft | null;
}

export interface History {
  /** Before each change, the last one at the end. */
  past: Moment[];
  /** What was undone, the first one to put back at the end. */
  future: Moment[];
}

export const NOTHING: History = { past: [], future: [] };

/** It is kept in the browser while someone is on another page: it cannot grow without end. */
export const MOST = 50;

/** A change leaves `before`. What had been undone cannot be put back any more. */
export const recorded = ({ past }: History, before: Moment): History => ({
  past: [...past, before].slice(-MOST),
  future: [],
});

/** One step back from `now`, or forward. `null` when there is none. */
export function stepped(
  { past, future }: History,
  now: Moment,
  way: "undo" | "redo",
): { history: History; moment: Moment } | null {
  const moment = (way === "undo" ? past : future).at(-1);
  if (!moment) return null;
  const history =
    way === "undo"
      ? { past: past.slice(0, -1), future: [...future, now] }
      : { past: [...past, now], future: future.slice(0, -1) };
  return { history, moment };
}

type Pressed = Pick<KeyboardEvent, "key" | "ctrlKey" | "metaKey" | "shiftKey" | "altKey">;

/**
 * What a shortcut asks for. Ctrl+R puts back: in this editor only, it does not reload. Cmd+R, on a
 * Mac, still does.
 */
export function askedBy(event: Pressed): "undo" | "redo" | null {
  const { ctrlKey, metaKey, shiftKey, altKey } = event;
  if (altKey || ctrlKey === metaKey) return null;
  const key = event.key.toLowerCase();
  if (key === "z") return shiftKey ? "redo" : "undo";
  // Ctrl+Shift+R reloads for good, for whoever really wants to.
  return ctrlKey && !shiftKey && (key === "r" || key === "y") ? "redo" : null;
}

const TYPED = "input:not([type=checkbox], [type=radio]), textarea";

/** The field where someone is writing. A name is a single change, not one for each letter. */
export const writtenIn = (element: Element | null) => (element?.matches(TYPED) ? element : null);

/** Whether a field undoes by itself: what is written there is not on the screen that is arranged. */
export const undoesAlone = (element: Element | null) =>
  Boolean(writtenIn(element)?.matches("[type=search], [data-undoes-alone]"));
