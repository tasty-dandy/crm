/** What a message of a contract is made of, as the screen tells it, and what is about people in it. */
import type { WebhookContract } from "../../api/types/WebhookContract.ts";
import type { ContractField } from "../../api/types/ContractField.ts";
import type { ContractModel } from "../../api/types/ContractModel.ts";
import type { ContractShape } from "../../api/types/ContractShape.ts";
import { t } from "../../i18n/index.ts";

/** Where a model is in a message. */
export interface Section {
  model: ContractModel;
  /** `lignes[ ]`. Empty at the top. */
  path: string;
  /** In a list, whose lines all look like this. */
  list: boolean;
  /** Whether what holds it is required. `null` at the top. */
  required: boolean | null;
  /** It is only one of those that can be there. */
  choice: boolean;
  rows: Row[];
  /** Keys of the models whose properties it has too, and that are told elsewhere. */
  also: string[];
}

export interface Row {
  /** `client.nom` */
  path: string;
  field: ContractField;
  required: boolean;
  /** Keys of its models, when they are told elsewhere. */
  same: string[];
}

const inside = (path: string, { wraps }: ContractShape) =>
  path + wraps.map((wrap) => (wrap === "list" ? "[ ]" : "{ }")).join("");

/**
 * Each model is told once, where it is first met: one can contain itself. What holds a model is
 * told by the section of this model, just after.
 */
export function sectionsOf(contract: WebhookContract, method: string): Section[] {
  const body = contract.methods.find((one) => one.name === method)?.body;
  return body ? sectionsIn(contract.models, body) : [];
}

/** The same for a single value, whatever it is in. `models`: those that it leads to. */
export function sectionsIn(all: ContractModel[], body: ContractShape): Section[] {
  const models = new Map(all.map((model) => [model.key, model]));
  const met = new Set<string>();
  const sections: Section[] = [];
  type Held = Pick<Section, "path" | "required"> & { shape: ContractShape; requires: string[] };
  type Waiting = Omit<Section, "rows" | "also"> & { requires: string[] };
  /** Those of this shape that are not told yet. */
  const meet = ({ path, shape, required, requires }: Held): Waiting[] =>
    shape.models.flatMap((key) => {
      const model = models.get(key);
      if (!model || met.has(key)) return [];
      met.add(key);
      const list = shape.wraps.includes("list");
      return { model, path, list, required, choice: shape.models.length > 1, requires };
    });
  // The next one is the last: what is inside a model follows it.
  const waiting = meet({
    path: inside("", body),
    shape: body,
    required: null,
    requires: [],
  }).reverse();
  for (let one = waiting.pop(); one; one = waiting.pop()) {
    const { requires, ...place } = one;
    const { model, path } = place;
    const next: Waiting[] = [];
    const also = model.parts.filter((key) => met.has(key));
    for (const key of model.parts) {
      const shape = { wraps: [], kinds: [], format: null, nullable: false, models: [key] };
      const parts = meet({ path, shape, required: null, requires: [...requires, ...model.requires] });
      next.push(...parts.map((part) => ({ ...part, list: false })));
    }
    const rows: Row[] = [];
    for (const field of model.fields) {
      const own = path ? `${path}.${field.key}` : field.key;
      const required = field.required || requires.includes(field.key);
      const told = meet({ path: inside(own, field.shape), shape: field.shape, required, requires: [] });
      next.push(...told);
      const same = field.shape.models.filter((key) => !told.some((other) => other.model.key === key));
      const more = field.shape.kinds.some((kind) => kind !== "object");
      if (!told.length || same.length || more) rows.push({ path: own, field, required, same });
    }
    sections.push({ ...place, rows, also });
    waiting.push(...next.reverse());
  }
  return sections;
}

/** The properties that are about people, by key of their model. Without any, all of it is. */
export type Marks = Record<string, string[]>;

export function markModel(marks: Marks, model: string, marked: boolean): Marks {
  const { [model]: before, ...others } = marks;
  return marked ? { ...others, [model]: before ?? [] } : others;
}

/** A property marks its model. Without any mark left, all of the model still is about people. */
export function markField(marks: Marks, model: string, field: string, marked: boolean): Marks {
  const others = (marks[model] ?? []).filter((key) => key !== field);
  return { ...marks, [model]: marked ? [...others, field].sort() : others };
}

/** What another contract still has of what was chosen, and the names of what it has lost. */
export function carried(contract: WebhookContract, exposed: string[], marks: Marks) {
  const methods = new Set(contract.methods.map(({ name }) => name));
  const models = new Map(contract.models.map((model) => [model.key, model]));
  const lost = exposed.filter((name) => !methods.has(name));
  const kept: Marks = {};
  for (const [key, fields] of Object.entries(marks)) {
    const model = models.get(key);
    if (!model) {
      lost.push(nameOf(key));
      continue;
    }
    const left = fields.filter((field) => model.fields.some((one) => one.key === field));
    const gone = fields.filter((field) => !left.includes(field));
    lost.push(...gone.map((field) => `${model.name ?? nameOf(key)}.${field}`));
    // All of the model would be about people otherwise, which nobody said.
    if (left.length || !fields.length) kept[key] = left;
  }
  return { exposed: exposed.filter((name) => methods.has(name)), marks: kept, lost };
}

/** From the end of its place, when the contract gives it no name. */
export function nameOf(key: string): string {
  const end = key.split("/").at(-1)!;
  return end.replaceAll("~1", "/").replaceAll("~0", "~");
}

/** The other methods whose messages have this model too. */
export function sharedWith(contract: WebhookContract, method: string): Map<string, string[]> {
  const shared = new Map<string, string[]>();
  for (const { name } of contract.methods) {
    if (name === method) continue;
    for (const { model } of sectionsOf(contract, name)) {
      shared.set(model.key, [...(shared.get(model.key) ?? []), name]);
    }
  }
  return shared;
}

/** The same choices, whatever their order. */
export const sameMarks = (one: Marks, other: Marks) => {
  const text = (marks: Marks) =>
    JSON.stringify(Object.entries(marks).map(([key, all]) => [key, [...all].sort()]).sort());
  return text(one) === text(other);
};

/** « date et heure », « texte ou nombre (liste) ». */
export function typeOf({ kinds, format, wraps, nullable }: ContractShape): string {
  const texts = t.webhooks;
  const formats: Partial<Record<string, string>> = texts.formats;
  const names = kinds.map((kind) => (kind === "text" && format && formats[format]) || texts.kinds[kind]);
  const what = names.length ? names.join(texts.or) : texts.unsaid;
  const held = wraps.map((wrap) => ` (${texts.wraps[wrap]})`).join("");
  return `${what}${held}${nullable ? texts.orEmpty : ""}`;
}
