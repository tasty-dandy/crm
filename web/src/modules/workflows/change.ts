/** What a workflow can ask of a record that changes: which field, from what to what. */
import type { GuardInformation } from "../../api/types/GuardInformation.ts";
import type { WorkflowChange } from "../../api/types/WorkflowChange.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { isMeasured, type Known as Values, optionsOf, typeOf, valueText } from "../guards/definition.ts";

/** While someone sets it. */
export interface DraftChange {
  field: string;
  /** Empty for any value. */
  from: string;
  to: string;
  /** How the server has to receive them. */
  as: "text" | "number" | "boolean";
}

const asOf = (value: unknown): DraftChange["as"] =>
  typeof value === "number" || typeof value === "boolean"
    ? (typeof value as "number" | "boolean")
    : "text";

const asFor = (information: GuardInformation | undefined): DraftChange["as"] =>
  information?.kind === "number" || information?.kind === "boolean" ? information.kind : "text";

export const changeDraft = ({ field, from, to }: WorkflowChange): DraftChange => ({
  field,
  from: String(from ?? ""),
  to: String(to ?? ""),
  as: asOf(from ?? to),
});

export function changeOf({ field, from, to, as }: DraftChange): WorkflowChange {
  const value = (text: string) => {
    if (!text) return null;
    if (as === "boolean") return text === "true";
    const number = as === "number" ? Number(text) : Number.NaN;
    // The server refuses what is no number.
    return Number.isFinite(number) ? number : text;
  };
  return { field, from: value(from), to: value(to) };
}

/** Only the event that tells that the record itself changed. */
export const canChange = (event: string, object: string) => event === `${object}.updated`;

const PARTS = ["field", "from", "to"] as const;

/** One thing to choose about the change. */
export interface ChangePart {
  key: (typeof PARTS)[number];
  label: string;
  help: string;
  value: string;
  type: "choice" | "number" | "date" | "text";
  choices: { value: string; label: string }[];
  /** The whole change after this choice. */
  after: (value: string) => DraftChange | null;
}

/** What to choose: the field, then its values as soon as it is one that has some. */
export function changeParts(values: Values, object: string, change: DraftChange | null): ChangePart[] {
  const texts = t.workflows;
  const all = typeOf(values, object)?.information ?? [];
  const information = all.find(({ key }) => key === change?.field);
  const offered = all.filter(
    // Those linked to it have events of their own.
    (one) =>
      one.key === change?.field || (one.kind !== "rows" && !one.archived && !isMeasured(one)),
  );
  const choices = offered.map(({ key, labels }) => ({ value: key, label: named(labels) }));
  const field: ChangePart = {
    key: "field",
    label: texts.changedField,
    help: texts.changedFieldHelp,
    value: change?.field ?? "",
    type: "choice",
    choices:
      change && !information ? [...choices, { value: change.field, label: change.field }] : choices,
    after: (key) =>
      key
        ? { field: key, from: "", to: "", as: asFor(all.find((one) => one.key === key)) }
        : null,
  };
  // Of a person, only that it is another one.
  if (!change || !information || ["person", "team"].includes(information.kind)) return [field];
  const part = (key: "from" | "to", label: string): ChangePart => {
    const options = optionsOf(values, information, change[key]);
    return {
      key,
      label,
      help: texts.anyValue,
      value: change[key],
      type: options
        ? "choice"
        : information.kind === "number" || information.kind === "date"
          ? information.kind
          : "text",
      choices: options ?? [],
      after: (value) => ({ ...change, [key]: value, as: asFor(information) }),
    };
  };
  const several = hasSeveral(information);
  return [
    field,
    part("from", several ? texts.loses : texts.from),
    part("to", several ? texts.receives : texts.to),
  ];
}

/** A list with several values: one goes away, or comes among others. */
const hasSeveral = ({ kind, comparisons }: GuardInformation) =>
  (kind === "list" || kind === "tree") && comparisons.includes("not_contains");

/** « Statut passe de Prospect à Client ». */
export function changeText(values: Values, object: string, change: DraftChange): string {
  const information = typeOf(values, object)?.information.find(({ key }) => key === change.field);
  const { from, to } = changeOf(change);
  const told = (value: unknown) => valueText(values, information, value);
  const texts = information && hasSeveral(information) ? t.workflows.valueMoves : t.workflows.changes;
  const name = information ? named(information.labels) : change.field;
  if (from === null) return to === null ? t.workflows.changes.any(name) : texts.to(name, told(to));
  return to === null ? texts.from(name, told(from)) : texts.both(name, told(from), told(to));
}
