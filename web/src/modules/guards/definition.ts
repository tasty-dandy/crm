import type { GuardComparison } from "../../api/types/GuardComparison.ts";
import type { GuardCondition } from "../../api/types/GuardCondition.ts";
import type { GuardGroup } from "../../api/types/GuardGroup.ts";
import type { GuardInformation } from "../../api/types/GuardInformation.ts";
import type { GuardQuantity } from "../../api/types/GuardQuantity.ts";
import type { GuardRecordType } from "../../api/types/GuardRecordType.ts";
import type { Matching } from "../../api/types/Matching.ts";
import type { ValueList } from "../../api/types/ValueList.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { number } from "../../i18n/words.ts";
import { calendarDate } from "../../ui/format.ts";
import { readNumber, typedNumber } from "../schemas/numbers.ts";
import { pathName } from "../schemas/valueTree.ts";

/** What conditions can be about, and the lists that their values are in. */
export interface Known {
  types: GuardRecordType[];
  lists: ValueList[];
}

/** Groups inside groups, at most. The server has the last word. */
export const MAX_LEVELS = 3;

/** Conditions being changed. Each one keeps its `id` while others come and go. */
export interface GroupDraft {
  matching: Matching;
  conditions: Draft[];
}

export type Draft = { id: number } & (FieldDraft | ({ type: "group" } & GroupDraft) | RelatedDraft);

export interface FieldDraft {
  type: "field";
  field: string;
  is: GuardComparison;
  /** As typed. The two ends for « between », any number for « one of ». */
  values: string[];
  /** Information of the other record to compare with, instead of a value. */
  other: string | null;
}

export type RelatedDraft = {
  type: "related";
  relation: string;
  quantity: GuardQuantity;
  least: string;
} & GroupDraft;

let last = 0;
const newId = () => ++last;

export const typeOf = ({ types }: Known, object: string) =>
  types.find((type) => type.object === object);

export const informationOf = (known: Known, object: string, key: string) =>
  typeOf(known, object)?.information.find((information) => information.key === key);

const relationOf = (known: Known, object: string, key: string) =>
  typeOf(known, object)?.relations.find((relation) => relation.key === key);

/** Type of record that a relation leads to. */
export const targetOf = (known: Known, object: string, key: string) =>
  relationOf(known, object, key)?.to ?? "";

/** Those that take no value. */
export const isAlone = (is: GuardComparison) => ["me", "empty", "filled"].includes(is);
/** Those that can take the value of another record. */
export const canCompare = (is: GuardComparison) =>
  !isAlone(is) && is !== "between" && is !== "one_of";

/** The information of the other record that this one can be compared with. */
export const alike = (known: Known, other: string, information: GuardInformation) =>
  (typeOf(known, other)?.information ?? []).filter(
    ({ kind, list, choices }) =>
      kind === information.kind &&
      list === information.list &&
      choices.map(({ key }) => key).join() === information.choices.map(({ key }) => key).join(),
  );

/** A condition on this information, with nothing chosen yet. */
export function fieldDraft({ key, comparisons, kind }: GuardInformation): FieldDraft {
  return {
    type: "field",
    field: key,
    is: comparisons[0]!,
    values: kind === "boolean" ? ["true"] : [],
    other: null,
  };
}

export function newField(known: Known, object: string): Draft {
  const information = typeOf(known, object)!.information.find(({ archived }) => !archived)!;
  return { id: newId(), ...fieldDraft(information) };
}

export const newGroup = (known: Known, object: string): Draft => ({
  id: newId(),
  type: "group",
  matching: "any",
  conditions: [newField(known, object)],
});

export const newRelated = (known: Known, object: string): Draft => ({
  id: newId(),
  type: "related",
  relation: typeOf(known, object)!.relations[0]!.key,
  quantity: "some",
  least: "2",
  matching: "all",
  conditions: [],
});

export function draftOf(group: GuardGroup): GroupDraft {
  return { matching: group.matching, conditions: group.conditions.map(conditionDraft) };
}

function conditionDraft(condition: GuardCondition): Draft {
  const id = newId();
  switch (condition.type) {
    case "field": {
      const { value } = condition;
      const values = value === undefined ? [] : Array.isArray(value) ? value : [value];
      return {
        id,
        type: "field",
        field: condition.field,
        is: condition.is,
        values: values.map((one) => (typeof one === "number" ? typedNumber(one) : String(one))),
        other: condition.other ?? null,
      };
    }
    case "group":
      return { id, type: "group", ...draftOf(condition) };
    case "related":
      return {
        id,
        type: "related",
        relation: condition.relation,
        quantity: condition.quantity,
        least: String(condition.least ?? 2),
        ...draftOf(condition),
      };
  }
}

/** What to send. A value that is missing or means nothing is left out: the server tells where. */
export function groupOf(known: Known, object: string, draft: GroupDraft): GuardGroup {
  return {
    matching: draft.matching,
    conditions: draft.conditions.map((condition) => conditionOf(known, object, condition)),
  };
}

function conditionOf(known: Known, object: string, draft: Draft): GuardCondition {
  switch (draft.type) {
    case "field": {
      const { type, field, is, other } = draft;
      if (other !== null) return { type, field, is, other };
      const value = valueOf(informationOf(known, object, field), draft);
      return { type, field, is, ...(value !== undefined && { value }) };
    }
    case "group":
      return { type: "group", ...groupOf(known, object, draft) };
    case "related": {
      const { type, relation, quantity, least } = draft;
      const count = readNumber(least);
      return {
        type,
        relation,
        quantity,
        ...(quantity === "at_least" && Number.isInteger(count) && { least: count! }),
        ...groupOf(known, targetOf(known, object, relation), draft),
      };
    }
  }
}

function valueOf(information: GuardInformation | undefined, { is, values }: FieldDraft) {
  if (isAlone(is)) return undefined;
  const read = (text: string | undefined) => {
    if (!text?.trim()) return undefined;
    if (information?.kind === "boolean") return text === "true";
    return information?.kind === "number" ? (readNumber(text) ?? undefined) : text;
  };
  if (is === "between") {
    const ends = [read(values[0]), read(values[1])];
    return ends.every((end) => end !== undefined) ? ends : undefined;
  }
  if (is === "one_of") return values.length > 0 ? values : undefined;
  return read(values[0]);
}

/** Whether nothing is missing: it can be tried before it is saved. */
export const isComplete = ({ conditions }: GuardGroup): boolean =>
  conditions.length > 0 && conditions.every(isWhole);

function isWhole(condition: GuardCondition): boolean {
  switch (condition.type) {
    case "field":
      return (
        isAlone(condition.is) || condition.value !== undefined || condition.other !== undefined
      );
    case "group":
      return isComplete(condition);
    case "related":
      return (
        (condition.quantity !== "at_least" || condition.least !== undefined) &&
        condition.conditions.every(isWhole)
      );
  }
}

/** « Statut est Client et (Secteur est dans Commerce ou Effectif est supérieur à 50) ». */
export function sentence(known: Known, object: string, group: GuardGroup): string {
  const word = group.matching === "all" ? t.guards.and : t.guards.or;
  return group.conditions
    .map((condition) => {
      const text = phrase(known, object, condition);
      return condition.type === "group" ? `(${text})` : text;
    })
    .join(` ${word} `);
}

export function phrase(known: Known, object: string, condition: GuardCondition): string {
  const texts = t.guards;
  switch (condition.type) {
    case "field": {
      const { field, is, value, other } = condition;
      const information = informationOf(known, object, field);
      const name = information ? named(information.labels) : field;
      const start = `${name} ${texts.comparisons[is]}`;
      if (other !== undefined) {
        // Both records are often of the same type: the names alone would not tell them apart.
        const theirs = known.types.flatMap((type) => type.information);
        const same = theirs.find(({ key }) => key === other);
        return `${start} ${texts.ofOther(same ? named(same.labels) : other)}`;
      }
      if (value === undefined) return start;
      const all = (Array.isArray(value) ? value : [value]).map((one) =>
        valueText(known, information, one),
      );
      return `${start} ${all.join(is === "between" ? ` ${texts.and} ` : ", ")}`;
    }
    case "group":
      return sentence(known, object, condition);
    case "related": {
      const relation = relationOf(known, object, condition.relation);
      const name = relation ? named(relation.labels) : condition.relation;
      const start = texts.has[condition.quantity](name, number(condition.least ?? 0));
      if (condition.conditions.length === 0) return start;
      return `${start} (${sentence(known, relation?.to ?? "", condition)})`;
    }
  }
}

function valueText(known: Known, information: GuardInformation | undefined, value: unknown) {
  if (typeof value === "boolean") return value ? t.common.yes : t.common.no;
  if (typeof value === "number") return number(value);
  const text = String(value);
  if (information?.kind === "date") return calendarDate(text);
  if (information?.kind === "text") return t.guards.quoted(text);
  const choice = information?.choices.find(({ key }) => key === text);
  if (choice) return named(choice.labels);
  const values = known.lists.find(({ key }) => key === information?.list)?.values ?? [];
  const found = values.find(({ key }) => key === text);
  return found ? pathName(values, found.id) : text;
}
