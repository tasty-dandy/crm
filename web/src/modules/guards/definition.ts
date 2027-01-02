import type { GuardComparison } from "../../api/types/GuardComparison.ts";
import type { GuardCondition } from "../../api/types/GuardCondition.ts";
import type { GuardGroup } from "../../api/types/GuardGroup.ts";
import type { GuardInformation } from "../../api/types/GuardInformation.ts";
import type { GuardQuantity } from "../../api/types/GuardQuantity.ts";
import type { GuardRecordType } from "../../api/types/GuardRecordType.ts";
import type { GuardRelation } from "../../api/types/GuardRelation.ts";
import type { Country } from "../../api/types/Country.ts";
import type { Matching } from "../../api/types/Matching.ts";
import type { ValueList } from "../../api/types/ValueList.ts";
import { sortedByName } from "../../core/countryList.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { number } from "../../i18n/words.ts";
import { calendarDate, inDays } from "../../ui/format.ts";
import { readNumber, typedNumber } from "../schemas/numbers.ts";
import { keyOptions, pathName } from "../schemas/valueTree.ts";

/** What conditions can be about, and the lists that their values are in. */
export interface Known {
  types: GuardRecordType[];
  lists: ValueList[];
  countries: Country[];
}

/** Until it is loaded. */
export const NOTHING_KNOWN: Known = { types: [], lists: [], countries: [] };

/** What conditions are on: a type of record, or what a relation leads to. */
export interface About {
  information: GuardInformation[];
  /** Only a type of record has some. */
  relations: GuardRelation[];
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
  /** Whether « Quai » and « quai » are different texts. */
  caseSensitive: boolean;
  /** Whether « Société » and « Societe » are different texts. */
  accentSensitive: boolean;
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

export const informationOf = (about: About, key: string) =>
  about.information.find((information) => information.key === key);

export const relationOf = (about: About, key: string) =>
  about.relations.find((relation) => relation.key === key);

const NOTHING: About = { information: [], relations: [] };

/** What a relation leads to. Relations cannot be followed any further. */
export const targetOf = (about: About, key: string): About => ({
  ...NOTHING,
  information: relationOf(about, key)?.information ?? [],
});

/** For whoever does not know the type of record: the same key means the same almost everywhere. */
export const anyOf = ({ types }: Known): About => ({
  information: types.flatMap(({ information }) => information),
  relations: types.flatMap(({ relations }) => relations),
});

const isCounted = (information: GuardInformation | undefined) =>
  information?.kind === "number" || information?.kind === "duration";

/** Where a record is in a workflow, and for how long. Not one of its fields: nothing can be
 *  written there, and no event tells that it changed. */
export const isMeasured = ({ key }: Pick<GuardInformation, "key">) => key.startsWith("workflow.");

/** Those that take no value. */
export const isAlone = (is: GuardComparison) => ["me", "empty", "filled"].includes(is);
/** Those that can take the value of another record. */
export const canCompare = (is: GuardComparison) =>
  !isAlone(is) && is !== "between" && is !== "one_of";

/** « Est parmi » says something else of a list with several values. */
export const comparisonText = (information: GuardInformation | undefined, is: GuardComparison) =>
  is === "me" && information?.kind === "team"
    ? t.guards.isMyTeam
    : information?.kind === "duration" && is in t.guards.durations
    ? t.guards.durations[is as keyof typeof t.guards.durations]
    : is === "one_of" && information?.comparisons.includes("not_contains")
    ? t.guards.containsOneOf
    : t.guards.comparisons[is];

/** Those of two texts, where capital letters and accents can matter. */
export const comparesTexts = (information: GuardInformation | undefined, is: GuardComparison) =>
  information?.kind === "text" && !isAlone(is);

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
    caseSensitive: false,
    accentSensitive: false,
  };
}

export function newField(about: About): Draft {
  const information = about.information.find(({ archived }) => !archived)!;
  return { id: newId(), ...fieldDraft(information) };
}

export const newGroup = (about: About): Draft => ({
  id: newId(),
  type: "group",
  matching: "any",
  conditions: [newField(about)],
});

export const newRelated = (about: About): Draft => ({
  id: newId(),
  type: "related",
  relation: about.relations[0]!.key,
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
        caseSensitive: condition.case_sensitive ?? false,
        accentSensitive: condition.accent_sensitive ?? false,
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
export function groupOf(about: About, draft: GroupDraft): GuardGroup {
  return {
    matching: draft.matching,
    conditions: draft.conditions.map((condition) => conditionOf(about, condition)),
  };
}

function conditionOf(about: About, draft: Draft): GuardCondition {
  switch (draft.type) {
    case "field": {
      const { type, field, is, other } = draft;
      const information = informationOf(about, field);
      const matching = comparesTexts(information, is) && {
        ...(draft.caseSensitive && { case_sensitive: true }),
        ...(draft.accentSensitive && { accent_sensitive: true }),
      };
      if (other !== null) return { type, field, is, other, ...matching };
      const value = valueOf(information, draft);
      return { type, field, is, ...(value !== undefined && { value }), ...matching };
    }
    case "group":
      return { type: "group", ...groupOf(about, draft) };
    case "related": {
      const { type, relation, quantity, least } = draft;
      const count = readNumber(least);
      return {
        type,
        relation,
        quantity,
        ...(quantity === "at_least" && Number.isInteger(count) && { least: count! }),
        ...groupOf(targetOf(about, relation), draft),
      };
    }
  }
}

function valueOf(information: GuardInformation | undefined, { is, values }: FieldDraft) {
  if (isAlone(is)) return undefined;
  const read = (text: string | undefined) => {
    if (!text?.trim()) return undefined;
    if (information?.kind === "boolean") return text === "true";
    return isCounted(information) ? (readNumber(text) ?? undefined) : text;
  };
  if (is === "between") {
    const ends = [read(values[0]), read(values[1])];
    return ends.every((end) => end !== undefined) ? ends : undefined;
  }
  if (is === "one_of") {
    const typed = [...new Set(values.map((value) => value.trim()).filter(Boolean))];
    return typed.length > 0 ? typed : undefined;
  }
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
export function sentence(known: Known, about: About, group: GuardGroup): string {
  const word = group.matching === "all" ? t.guards.and : t.guards.or;
  return group.conditions
    .map((condition) => {
      const text = phrase(known, about, condition);
      return condition.type === "group" ? `(${text})` : text;
    })
    .join(` ${word} `);
}

export function phrase(known: Known, about: About, condition: GuardCondition): string {
  const texts = t.guards;
  switch (condition.type) {
    case "field": {
      const { case_sensitive: cased, accent_sensitive: accented, ...plain } = condition;
      if (cased || accented) {
        const kept = texts.exactly[cased && accented ? "both" : cased ? "case" : "accents"];
        return `${phrase(known, about, plain)} (${kept})`;
      }
      const { field, is, value, other } = condition;
      const information = informationOf(about, field);
      const name = information ? named(information.labels) : field;
      const start = `${name} ${comparisonText(information, is)}`;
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
      return sentence(known, about, condition);
    case "related": {
      const relation = relationOf(about, condition.relation);
      const name = relation ? named(relation.labels) : condition.relation;
      const start = texts.has[condition.quantity](name, number(condition.least ?? 0));
      if (condition.conditions.length === 0) return start;
      return `${start} (${sentence(known, targetOf(about, condition.relation), condition)})`;
    }
  }
}

export interface Option {
  value: string;
  label: string;
}

/** The values that can be chosen. One put away stays where it is. */
export function optionsOf(known: Known, information: GuardInformation, current?: string): Option[] | null {
  switch (information.kind) {
    case "boolean":
      return [
        { value: "true", label: t.common.yes },
        { value: "false", label: t.common.no },
      ];
    case "choice":
      return information.choices.map(({ key, labels }) => ({ value: key, label: named(labels) }));
    case "country":
      return sortedByName(known.countries).map(({ iso2, names }) => ({
        value: iso2,
        label: named(names),
      }));
    case "list":
    case "tree": {
      const list = known.lists.find(({ key }) => key === information.list);
      return keyOptions(list?.values ?? [], current);
    }
    default:
      return null;
  }
}

export function valueText(known: Known, information: GuardInformation | undefined, value: unknown) {
  if (typeof value === "boolean") return value ? t.common.yes : t.common.no;
  if (typeof value === "number") {
    return information?.kind === "duration" ? inDays(value) : number(value);
  }
  const text = String(value);
  if (information?.kind === "date") return calendarDate(text);
  if (information?.kind === "text") return t.guards.quoted(text);
  if (information?.kind === "country") {
    const country = known.countries.find(({ iso2 }) => iso2 === text);
    return country ? named(country.names) : text;
  }
  const choice = information?.choices.find(({ key }) => key === text);
  if (choice) return named(choice.labels);
  const values = known.lists.find(({ key }) => key === information?.list)?.values ?? [];
  const found = values.find(({ key }) => key === text);
  return found ? pathName(values, found.id) : text;
}
