/** What is typed for a type of relation, line by line of its grid. */
import type { Labels } from "../../api/types/Labels.ts";
import type { RelationType } from "../../api/types/RelationType.ts";
import type { RelationTypeUpdate } from "../../api/types/RelationTypeUpdate.ts";
import type { Property, Value } from "../../property-grid/index.ts";

export type Draft = Record<string, Value>;

/** Names in several languages: one line for each. */
const TEXTS = ["labels", "inverse"] as const;

const CHOICES = [
  "source",
  "target",
  "sources",
  "targets",
  "middle",
  "guard",
  "offer_guard",
  "search_guard",
] as const;

export function draftOf(type: RelationType): Draft {
  const texts = TEXTS.flatMap((name) =>
    Object.entries(type[name]).map(([language, text]) => [`${name}.${language}`, text]),
  );
  return Object.fromEntries([...texts, ...CHOICES.map((key) => [key, type[key]])]);
}

/** Without what the grid no longer offers: an object of another module, a guard on another one. */
export function offeredIn(draft: Draft, properties: Property[]): Draft {
  const choices = new Map(
    properties.flatMap((one) => (one.type === "choice" && !one.readOnly ? [[one.key, one]] : [])),
  );
  return Object.fromEntries(
    Object.entries(draft).map(([key, value]) => {
      const choice = choices.get(key);
      const gone = choice && !choice.choices.some((one) => one.value === value);
      return [key, gone ? null : value];
    }),
  );
}

export const textsIn = (draft: Draft, name: (typeof TEXTS)[number]): Labels =>
  Object.fromEntries(
    Object.entries(draft)
      .filter(([key]) => key.startsWith(`${name}.`))
      .map(([key, text]) => [key.slice(name.length + 1), String(text ?? "")]),
  );

/** What is sent, but for the names. */
export const choicesIn = (draft: Draft) =>
  Object.fromEntries(CHOICES.map((key) => [key, draft[key] || null])) as Omit<
    RelationTypeUpdate,
    (typeof TEXTS)[number]
  >;
