/**
 * The names of the records that links lead to, or what is known of the files of the records. Whatever shows a value asks for them here
 * while it is drawn: those missing are read together, then it is drawn again.
 */
import type { LinkedRecord } from "../../api/types/LinkedRecord.ts";

/** `One`: what is known of each, by its id. */
export interface LinkNames<One = LinkedRecord> {
  /** `undefined`: not read yet. `null`: this person sees no such record. */
  get: (target: string, id: string) => One | null | undefined;
  /** One that was just found, and need not be read. */
  keep: (target: string, record: One) => void;
  /** Something changed: they are read again when they are next shown. */
  expire: () => void;
  /** To be told when others are known. */
  subscribe: (listener: () => void) => () => void;
  version: () => number;
}

/** What the server accepts at once. */
const MOST = 100;
/** Someone else may have changed them since. */
const FRESH = 60_000;

interface Known<One> {
  /** `undefined`: it could not be read. */
  record: One | null | undefined;
  until: number;
}

export function linkNames<One extends { id: string } = LinkedRecord>(
  load: (target: string, ids: string[]) => Promise<One[]>,
): LinkNames<One> {
  const known = new Map<string, Known<One>>();
  /** Those to ask for once everything is drawn, by target. */
  let waiting = new Map<string, Set<string>>();
  const asked = new Set<string>();
  const listeners = new Set<() => void>();
  let version = 0;
  const keyOf = (target: string, id: string) => `${target} ${id}`;
  function tell() {
    version++;
    for (const listener of listeners) listener();
  }
  function store(target: string, id: string, record: Known<One>["record"]) {
    known.set(keyOf(target, id), { record, until: Date.now() + FRESH });
  }
  function send() {
    const all = waiting;
    waiting = new Map();
    for (const [target, ids] of all) {
      const list = [...ids];
      for (let start = 0; start < list.length; start += MOST) {
        void read(target, list.slice(start, start + MOST));
      }
    }
  }
  async function read(target: string, ids: string[]) {
    try {
      const found = await load(target, ids);
      for (const id of ids) store(target, id, found.find((one) => one.id === id) ?? null);
    } catch {
      // What was known stays. Asked again later, not at once.
      for (const id of ids) store(target, id, known.get(keyOf(target, id))?.record);
    }
    for (const id of ids) asked.delete(keyOf(target, id));
    tell();
  }
  return {
    get(target, id) {
      const key = keyOf(target, id);
      const one = known.get(key);
      if ((!one || one.until < Date.now()) && !asked.has(key)) {
        asked.add(key);
        if (waiting.size === 0) setTimeout(send);
        waiting.set(target, (waiting.get(target) ?? new Set()).add(id));
      }
      return one?.record;
    },
    keep(target, record) {
      store(target, record.id, record);
      tell();
    },
    expire() {
      for (const one of known.values()) one.until = 0;
    },
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    version: () => version,
  };
}
