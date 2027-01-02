/** How the identifier of what a message is about is worked out, while it is chosen. */
import type { Identifying } from "../../api/types/Identifying.ts";
import type { WebhookContract } from "../../api/types/WebhookContract.ts";
import type { WebhookIdentifierInput } from "../../api/types/WebhookIdentifierInput.ts";
import type { ContractShape } from "../../api/types/ContractShape.ts";
import type { Marks } from "./structure.ts";

/** Not at all, from fields of the message, or as someone writes it. */
export type Way = "none" | "fields" | "expression";

/** Each way keeps what it had: whoever looks at another one loses nothing. */
export interface Draft {
  way: Way;
  /** Names from the top of the message, for each field. */
  fields: string[][];
  expression: string;
  shorten: boolean;
}

export type Drafts = Record<string, Draft>;
export type Inputs = Record<string, WebhookIdentifierInput>;

export const NONE: Draft = { way: "none", fields: [], expression: "", shorten: false };

const PLAIN = /^[A-Za-z_]\w*$/;

const pathOf = (names: string[]) =>
  `$${names.map((name) => (PLAIN.test(name) ? `.${name}` : `[${JSON.stringify(name)}]`)).join("")}`;

/** `$.numero`, or `[$.boutique, $.numero]`: the server joins them without mixing them up. */
export function expressionOf(fields: string[][]): string {
  const [first, ...others] = fields.map(pathOf);
  return others.length ? `[${[first, ...others].join(", ")}]` : (first ?? "");
}

const STEP = /\.([A-Za-z_]\w*)|\[("(?:[^"\\]|\\.)*")\]/y;

/** The fields of an expression that only has some. `null` for any other one. */
export function fieldsOf(expression: string): string[][] | null {
  const fields: string[][] = [];
  const text = expression.trim();
  const joined = text.startsWith("[") && text.endsWith("]");
  let at = joined ? 1 : 0;
  const end = joined ? text.length - 1 : text.length;
  while (at < end) {
    if (text[at] !== "$") return null;
    at += 1;
    const names: string[] = [];
    for (;;) {
      STEP.lastIndex = at;
      const step = STEP.exec(text);
      if (!step) break;
      try {
        names.push(step[1] ?? (JSON.parse(step[2]!) as string));
      } catch {
        return null;
      }
      at = STEP.lastIndex;
    }
    if (!names.length) return null;
    fields.push(names);
    if (at < end) {
      const comma = /,\s*/y;
      comma.lastIndex = at;
      if (!joined || !comma.test(text)) return null;
      at = comma.lastIndex;
      if (at >= end) return null;
    }
  }
  // What is shown as fields must be written again in the same way.
  return fields.length && expressionOf(fields) === text ? fields : null;
}

export function draftsOf(saved: Record<string, Identifying> = {}): Drafts {
  return Object.fromEntries(
    Object.entries(saved).map(([method, { expression, shorten }]) => {
      const fields = fieldsOf(expression);
      const way = fields ? "fields" : "expression";
      return [method, { way, fields: fields ?? [], expression, shorten }];
    }),
  );
}

/** What is written for this way. Empty while nothing is chosen. */
export const writtenIn = ({ way, fields, expression }: Draft) =>
  way === "fields" ? expressionOf(fields) : way === "expression" ? expression : "";

export function inputsOf(drafts: Drafts): Inputs {
  return Object.fromEntries(
    Object.entries(drafts)
      .filter(([, { way }]) => way !== "none")
      .map(([method, draft]) => [method, { expression: writtenIn(draft), shorten: draft.shorten }]),
  );
}

/** The first method whose way is chosen, and nothing else. */
export const unfinished = (drafts: Drafts) =>
  Object.entries(inputsOf(drafts)).find(([, { expression }]) => !expression.trim())?.[0] ?? null;

/** The methods that are not identified as they were, or no longer are. */
export function changedIn(drafts: Drafts, saved: Record<string, Identifying> = {}): string[] {
  const now = inputsOf(drafts);
  return [...new Set([...Object.keys(saved), ...Object.keys(now)])].filter(
    (method) =>
      now[method]?.expression !== saved[method]?.expression ||
      now[method]?.shorten !== saved[method]?.shorten,
  );
}

/** How deep a field is looked for: an object can contain itself. */
const MAX_DEPTH = 4;

/** A field that can identify a message: a single value, always at the same place. */
export interface Choice {
  names: string[];
  personal: boolean;
}

export function choicesOf(contract: WebhookContract, method: string, marks: Marks): Choice[] {
  const body = contract.methods.find(({ name }) => name === method)?.body;
  const models = new Map(contract.models.map((model) => [model.key, model]));
  const found = new Map<string, Choice>();
  const visit = (shape: ContractShape, names: string[], above: string[]) => {
    if (shape.wraps.length || names.length >= MAX_DEPTH) return;
    for (const key of shape.models) {
      const model = models.get(key);
      if (!model || above.includes(key)) continue;
      const inside = [...above, key];
      for (const { key: name, shape: value } of model.fields) {
        const place = [...names, name];
        const simple = !value.kinds.length || value.kinds.some((kind) => kind !== "object" && kind !== "list");
        if (simple && !value.wraps.length && !value.models.length) {
          const marked = marks[key];
          const personal = Boolean(marked && (!marked.length || marked.includes(name)));
          const id = JSON.stringify(place);
          found.set(id, { names: place, personal: personal || Boolean(found.get(id)?.personal) });
        }
        visit(value, place, inside);
      }
      visit({ ...shape, models: model.parts }, names, inside);
    }
  };
  if (body) visit(body, [], []);
  return [...found.values()];
}
