/**
 * What someone goes on typing while what they sent is on its way: it stays there once the
 * server answers. Whatever they left alone becomes what the server kept.
 */
import { type Dispatch, type SetStateAction, useLayoutEffect, useRef, useState } from "react";

type Fields = Record<string, unknown>;

const isFields = (value: unknown): value is Fields =>
  typeof value === "object" && value !== null && !Array.isArray(value);

/** Whatever the order of the fields. What is not defined is as if it was not there. */
export function equal(one: unknown, other: unknown): boolean {
  if (Object.is(one, other)) return true;
  if (Array.isArray(one) && Array.isArray(other)) {
    return one.length === other.length && one.every((item, rank) => equal(item, other[rank]));
  }
  if (!isFields(one) || !isFields(other)) return false;
  return [...new Set([...Object.keys(one), ...Object.keys(other)])].every((key) =>
    equal(one[key], other[key]),
  );
}

/** What tells an item of a list from the others, wherever it goes: first what the screen gave it. */
function nameOf(item: unknown): unknown {
  if (!isFields(item)) return null;
  return typeof item.id === "number" ? item.id : (item.key ?? item.id ?? null);
}

/** The items by their name. `null` when some have none, or the same one. */
function byName(items: unknown[]): Map<unknown, unknown> | null {
  const all = new Map(items.map((item) => [nameOf(item), item]));
  return all.has(null) || all.size < items.length ? null : all;
}

/**
 * `now`, with what the server kept wherever nothing was changed since it was sent. The items of
 * a list follow their `id`, or their `key`. Another list is kept whole as soon as it changed,
 * like one that the server kept otherwise than it was sent.
 */
export function keepTyped<T>(sent: T, saved: T, now: T): T {
  return merged(sent, saved, now) as T;
}

function merged(sent: unknown, saved: unknown, now: unknown): unknown {
  if (equal(now, sent)) return saved;
  if (Array.isArray(sent) && Array.isArray(saved) && Array.isArray(now)) {
    const [before, after] = [byName(sent), byName(saved)];
    if (!before || !after || !byName(now) || sent.length !== saved.length) return now;
    return now.map((item: unknown) => {
      const name = nameOf(item);
      if (!before.has(name) || !after.has(name)) return item;
      const kept = after.get(name);
      const all = merged(before.get(name), kept, item);
      // A key never changes once it is saved, even if it came from a name that did since.
      const hasKey = isFields(all) && isFields(kept) && typeof kept.key === "string";
      return hasKey ? { ...all, key: kept.key } : all;
    });
  }
  if (!isFields(sent) || !isFields(saved) || !isFields(now)) return now;
  const all: Fields = {};
  for (const key of new Set([...Object.keys(saved), ...Object.keys(now)])) {
    if (!(key in now)) {
      // Taken away since. Otherwise the server added it.
      if (!(key in sent)) all[key] = saved[key];
    } else if (key in sent && !(key in saved)) {
      if (!equal(now[key], sent[key])) all[key] = now[key];
    } else {
      all[key] = key in sent ? merged(sent[key], saved[key], now[key]) : now[key];
    }
  }
  return all;
}

/**
 * What the server kept, with the numbers that the screen gave to the items of its lists: what
 * is open stays open, and what was added since has the number of nothing else.
 */
export function withOwnIds<T>(sent: T, saved: T): T {
  return numbered(sent, saved) as T;
}

function numbered(sent: unknown, saved: unknown): unknown {
  if (Array.isArray(sent) && Array.isArray(saved)) {
    if (sent.length !== saved.length) return saved;
    return saved.map((item: unknown, rank) => numbered(sent[rank], item));
  }
  if (!isFields(sent) || !isFields(saved)) return saved;
  return Object.fromEntries(
    Object.entries(saved).map(([key, value]) => [
      key,
      key === "id" && typeof sent.id === "number" ? sent.id : numbered(sent[key], value),
    ]),
  );
}

/** What is shown last: an answer may come long after it was asked for. */
function useLatest<T>(value: T) {
  const latest = useRef(value);
  useLayoutEffect(() => {
    latest.current = value;
  });
  return latest;
}

/**
 * For a screen that shows what the server has until someone types. `sends` is told what goes to
 * the server when it goes, and `keeps` that it was saved: it says whether nothing is left to save.
 */
export function useTyped<T>(saved: T, resumed: T | null | (() => T | null) = null) {
  const [now, setTyped] = useState(resumed);
  const [answered, setAnswered] = useState(false);
  // What was read again since may already have it.
  const typed = answered && now !== null && equal(now, saved) ? null : now;
  const latest = useLatest(typed);
  const sent = useRef<{ draft: T } | null>(null);
  return {
    typed,
    draft: typed ?? saved,
    setTyped,
    sends: (draft: T) => {
      sent.current = { draft };
    },
    /** `merge`: with what only the server knows. */
    keeps: (merge?: (sent: T, now: T) => T): boolean => {
      const { current: left } = latest;
      const draft = sent.current ? sent.current.draft : left;
      if (left === null || draft === null || equal(left, draft)) {
        setTyped(null);
        return true;
      }
      setAnswered(true);
      if (merge) setTyped((now) => now && merge(draft, now));
      return false;
    },
  };
}

/**
 * For a screen that holds all that it shows. `setFirst`: what it compares with, to tell what
 * changed. `sends` and `keeps` are those of `useTyped`, with what the server kept, that may be
 * told from what was sent.
 */
export function useTyping<T>(
  now: T,
  setNow: Dispatch<SetStateAction<T>>,
  setFirst?: (saved: T) => void,
) {
  const latest = useLatest(now);
  const sent = useRef<{ draft: T } | null>(null);
  return {
    sends: (draft: T) => {
      sent.current = { draft };
    },
    keeps: (answer: T | ((sent: T) => T)): boolean => {
      const draft = sent.current ? sent.current.draft : latest.current;
      const told = typeof answer === "function" ? (answer as (sent: T) => T)(draft) : answer;
      const saved = withOwnIds(draft, told);
      setFirst?.(saved);
      setNow((now) => keepTyped(draft, saved, now));
      return equal(latest.current, draft);
    },
  };
}

/** For a screen that stays there when what it is about is gone: `again` empties it. */
export function useStartAgain(gone: boolean, again: () => void) {
  const [was, setWas] = useState(gone);
  if (was === gone) return;
  setWas(gone);
  if (gone) again();
}
