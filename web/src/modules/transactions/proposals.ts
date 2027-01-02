/** What to propose while someone writes the script of a step. */
import type { WebhookContract } from "../../api/types/WebhookContract.ts";
import type { ContractShape } from "../../api/types/ContractShape.ts";
import type { Proposal, Proposals } from "../../ui/code/index.tsx";
import { t } from "../../i18n/index.ts";
import { typeOf } from "../webhooks/structure.ts";
import { pathPart } from "./steps.ts";

/** Something that a script can read, and what is in it. */
export interface Readable {
  name: string;
  about?: string | undefined;
  /** What is in it is in each of its elements. */
  list?: boolean;
  /** An object can contain itself: only what is looked for is read. */
  fields?: () => Readable[];
}

/** What a message of this method has, as its contract tells. */
export function readableOf(
  contract: {
    models: WebhookContract["models"];
    methods: Pick<WebhookContract["methods"][number], "name" | "body">[];
  },
  method: string,
): Readable[] {
  const models = new Map(contract.models.map((model) => [model.key, model]));
  const inside = (shape: ContractShape, above: string[] = []): Readable[] => {
    const all = shape.models.flatMap((key) => {
      const model = models.get(key);
      if (!model || above.includes(key)) return [];
      const own = model.fields.map((field) => ({
        name: field.key,
        about: typeOf(field.shape),
        list: field.shape.wraps.includes("list"),
        fields: () => inside(field.shape),
      }));
      return [...own, ...inside({ ...shape, models: model.parts }, [...above, key])];
    });
    return [...new Map(all.map((one) => [one.name, one])).values()];
  };
  const body = contract.methods.find(({ name }) => name === method)?.body;
  return body ? inside(body) : [];
}

type Path = (string | number)[];

/** An object that the script writes, from its brace. */
interface Written {
  from: number;
  to: number;
  parent: Written | null;
  /** What `$` is inside it. */
  source: { from: number; to: number; path: Path } | null;
}

interface Found {
  written: Written | null;
  /** Where the text begins that the cursor is in. */
  text: number | null;
}

const STEP = /\s*(?:\.([\p{L}_][\p{L}\p{N}_]*)|\[\s*(?:(\d+|\*)|("(?:[^"\\]|\\.)*"))\s*\])/uy;

function pathAt(script: string, at: number): { path: Path; to: number } {
  const path: Path = [];
  let to = at;
  for (;;) {
    STEP.lastIndex = to;
    const step = STEP.exec(script);
    if (!step) return { path, to };
    path.push(step[1] ?? (step[3] ? textOf(step[3]) : 0));
    to = STEP.lastIndex;
  }
}

function textOf(quoted: string): string {
  try {
    return JSON.parse(quoted) as string;
  } catch {
    return quoted.slice(1, -1);
  }
}

/** Where the cursor is, in a script that may not be finished. */
function find(script: string, cursor: number): Found {
  let open: Written | null = null;
  let written: Written | null = null;
  let text: number | null = null;
  const closed: Written[] = [];
  for (let at = 0; at < script.length; at++) {
    if (at === cursor) written = open;
    const sign = script[at];
    if (sign === '"') {
      const from = at;
      at++;
      while (at < script.length && script[at] !== '"') at += script[at] === "\\" ? 2 : 1;
      if (cursor > from && cursor <= at) {
        written = open;
        text = from;
      }
      const name = script.slice(from + 1, at);
      const value = /^"\s*:\s*\$/.exec(script.slice(at, at + 200));
      if (open && value && (name === "$source" || name === "$")) {
        const start = at + value[0].length;
        const { path, to } = pathAt(script, start);
        open.source = { from: start - 1, to, path };
      }
    } else if (sign === "{") {
      open = { from: at, to: Infinity, parent: open, source: null };
    } else if (sign === "}" && open) {
      open.to = at;
      closed.push(open);
      open = open.parent;
    }
  }
  if (cursor >= script.length && text === null) written = open;
  return { written, text };
}

function follow(from: Readable | null, path: Path): Readable | null {
  let now = from;
  for (const step of path) {
    if (!now) return null;
    if (typeof step === "number") now = now.list ? { ...now, list: false } : null;
    else now = now.list ? null : (now.fields?.().find(({ name }) => name === step) ?? null);
  }
  return now;
}

/** What `$` is for what is written there. */
function current(root: Readable, written: Written | null, cursor: number): Readable | null {
  if (!written) return root;
  const outside = current(root, written.parent, cursor);
  const { source } = written;
  if (!source || (cursor >= source.from && cursor <= source.to)) return outside;
  const found = follow(outside, source.path);
  // Each element in turn.
  return found && { ...found, list: false };
}

/** A path, up to the name that someone is writing. */
const BEFORE = /\$((?:\.[\p{L}_][\p{L}\p{N}_]*|\[(?:\d+|\*|"(?:[^"\\]|\\.)*")\])*?)(\.[\p{L}\p{N}_]*)?$/u;
/** A word that could be the one of a function: where a value can begin. */
const WORD = /(?:^|[{,[(:+!=<>&|?-])\s*([a-z]+)$/i;
const ASKED = /(?:^|[{,[(:\s+])\s*$/;

/**
 * `readable`: what `$` has at the top. `fields`: those of the record, for who writes what the
 * script gives. `functions`: what it can call.
 */
export function proposalsFor(
  script: string,
  cursor: number,
  readable: Readable[],
  fields: Proposal[],
  functions: Proposal[] = [],
): Proposals | null {
  const { written, text } = find(script, cursor);
  if (text !== null) {
    const before = script.slice(0, text).trimEnd().at(-1);
    // Only a name of what is given, not of an object inside it.
    if (!written || written.parent || (before !== "{" && before !== ",")) return null;
    const closing = script[cursor] === '"' ? "" : '": ';
    return {
      from: text + 1,
      options: fields.map((field) => ({ ...field, insert: field.name + closing })),
    };
  }
  const root: Readable = { name: "$", fields: () => readable };
  const here = current(root, written, cursor);
  const before = BEFORE.exec(script.slice(0, cursor));
  if (!before) {
    const word = WORD.exec(script.slice(0, cursor))?.[1];
    if (word) {
      const options = functions.filter(({ name }) => name.startsWith(word.toLowerCase()));
      return options.length > 0 ? { from: cursor - word.length, options } : null;
    }
    // Nothing is written yet, and someone asks.
    if (!here || !ASKED.test(script.slice(0, cursor))) return null;
    return { from: cursor, asked: true, options: [...optionsOf(here, "$"), ...functions] };
  }
  const { path } = pathAt(before[1]!, 0);
  const place = follow(here, path);
  if (!place || place.list) return null;
  return { from: cursor - (before[2]?.length ?? 0), options: optionsOf(place, "") };
}

const optionsOf = ({ fields }: Readable, start: string): Proposal[] =>
  (fields?.() ?? []).map(({ name, about }) => ({
    name: `${start}.${name}`,
    about,
    insert: start + pathPart(name),
  }));

/** What checks the data, with the message of whoever writes the script. */
const CHECKS = {
  warn: "value, condition, message",
  ensure: "value, condition, message",
  require: "value, message",
  requirethat: "condition, message",
  isemail: "text",
  isurl: "text",
  isuuid: "text",
  isiban: "text",
} as const;

export const checks = (): Proposal[] =>
  Object.entries(CHECKS).map(([name, given]) => ({
    name: `${name}(${given})`,
    about: t.transactions.checks[name as keyof typeof CHECKS],
    insert: `${name}(`,
  }));
