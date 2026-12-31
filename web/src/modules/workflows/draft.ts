/** A workflow while someone sets it. */
import type { Labels } from "../../api/types/Labels.ts";
import type { PresetFill } from "../../api/types/PresetFill.ts";
import type { TextPart } from "../../api/types/TextPart.ts";
import type { Workflow } from "../../api/types/Workflow.ts";
import type { WorkflowAction } from "../../api/types/WorkflowAction.ts";
import type { WorkflowDefinition } from "../../api/types/WorkflowDefinition.ts";
import type { WorkflowBound } from "../../api/types/WorkflowBound.ts";
import type { WorkflowMoment } from "../../api/types/WorkflowMoment.ts";
import type { WorkflowQuantity } from "../../api/types/WorkflowQuantity.ts";
import type { WorkflowRecords } from "../../api/types/WorkflowRecords.ts";
import { changeDraft, changeOf, type DraftChange } from "./change.ts";

export interface DraftStart {
  /** Only here, to tell them apart. */
  id: number;
  /** Empty until it is chosen. */
  event: string;
  /** What must have changed. `null` when anything will do. */
  change: DraftChange | null;
  guard: string | null;
  /** For an event of the company, by type of the record that sends it: where the one that
   * follows the workflow is. The record itself when nothing is said of its own type. */
  follows: Record<string, string>;
}

/** What a way waits for, among the records of the workflow. */
export interface DraftRecords {
  object: string;
  /** Key of a guard, without which all of them count. */
  filter: string | null;
  /** `null`: only the total matters. */
  quantity: WorkflowQuantity | null;
  least: number | null;
  /** Key of the guard that they meet. */
  guard: string | null;
  /** What is added up. Empty without any total. */
  field: string;
  is: WorkflowBound;
  value: number | null;
}

export interface DraftWay {
  id: number;
  /** `records`: by itself, once they are ready. */
  by: "button" | "event" | "records";
  button: Labels;
  confirm: boolean;
  question: TextPart[];
  /** Their ids. Without any, those who can change the record. */
  roles: string[];
  event: string;
  change: DraftChange | null;
  guard: string | null;
  records: DraftRecords | null;
  otherwise: Labels;
  /** `id` of a step. `null` until it is chosen. */
  to: number | null;
}

/** The call of a service on entering a step, or on leaving it. */
export interface DraftAction {
  /** Among those of the same list. */
  id: number;
  /** Among those of the workflow: the next ones name the record that it makes so. */
  key: string;
  service: string;
  context: Record<string, string>;
  guard: string | null;
  /** By key of field. The others stay empty. */
  values: Record<string, PresetFill>;
}

export interface DraftStep {
  id: number;
  key: string;
  /** Its key never changes any more. */
  saved: boolean;
  labels: Labels;
  fields: string[];
  ways: DraftWay[];
  /** On entering it, and on leaving it. */
  actions: Record<WorkflowMoment, DraftAction[]>;
}

export interface WorkflowDraft {
  labels: Labels;
  multiple: boolean;
  starts: DraftStart[];
  /** The first one is where it starts. */
  steps: DraftStep[];
}

/** The next one: never one that something there has. */
export const nextId = (parts: { id: number }[]) => Math.max(-1, ...parts.map(({ id }) => id)) + 1;

export const newStart = (starts: DraftStart[]): DraftStart => ({
  id: nextId(starts),
  event: "",
  change: null,
  guard: null,
  follows: {},
});

export const newStep = (steps: DraftStep[]): DraftStep => ({
  id: nextId(steps),
  key: "",
  saved: false,
  labels: {},
  fields: [],
  ways: [],
  actions: { enter: [], exit: [] },
});

export const newRecords = (object: string): DraftRecords => ({
  object,
  filter: null,
  quantity: "all",
  least: null,
  guard: null,
  field: "",
  is: "at_least",
  value: null,
});

export const newWay = (ways: DraftWay[], more: Partial<DraftWay> = {}): DraftWay => ({
  id: nextId(ways),
  by: "event",
  button: {},
  confirm: false,
  question: [],
  roles: [],
  event: "",
  change: null,
  guard: null,
  records: null,
  otherwise: {},
  to: null,
  ...more,
});

/** The key of the next action: `action_1`, that nobody has to type. */
function nextKey({ steps }: WorkflowDraft): string {
  const taken = steps.flatMap(({ actions }) =>
    [...actions.enter, ...actions.exit].map(({ key }) => key),
  );
  let rank = taken.length + 1;
  while (taken.includes(`action_${rank}`)) rank++;
  return `action_${rank}`;
}

export const newAction = (
  draft: WorkflowDraft,
  others: DraftAction[],
  more: Pick<DraftAction, "service" | "context" | "values">,
): DraftAction => ({ id: nextId(others), key: nextKey(draft), guard: null, ...more });

const actionsOf = (actions: WorkflowAction[] = []): DraftAction[] =>
  actions.map((action, id) => ({ ...action, id }));

const sentActions = (actions: DraftAction[]): WorkflowAction[] =>
  actions.map(({ key, service, context, guard, values }) => ({
    key,
    service,
    context,
    guard,
    values,
  }));

const recordsDraft = ({ object, filter, count, total }: WorkflowRecords): DraftRecords => ({
  object,
  filter,
  quantity: count?.quantity ?? null,
  least: count?.least ?? null,
  guard: count?.guard ?? null,
  field: total?.field ?? "",
  is: total?.is ?? "at_least",
  value: total?.value ?? null,
});

function recordsOf(records: DraftRecords): WorkflowRecords {
  const { object, filter, quantity, least, guard, field, is, value } = records;
  const many = quantity === "at_least" && least !== null && Number.isInteger(least) && least > 0;
  return {
    object,
    filter,
    count: quantity && { quantity, least: many ? least : null, guard: guard ?? "" },
    // The server asks for one of them.
    total: field || quantity === null ? { field, is, value } : null,
  };
}

export function draftOf({ labels, definition }: Pick<Workflow, "labels" | "definition">): WorkflowDraft {
  const { multiple, starts, steps } = definition;
  return {
    labels,
    multiple,
    starts: starts.map(({ event, change, guard, follows }, id) => ({
      id,
      event,
      change: change ? changeDraft(change) : null,
      guard,
      follows: follows ?? {},
    })),
    steps: steps.map(({ key, labels, fields, transitions, actions, exit_actions }, id) => ({
      id,
      key,
      saved: true,
      labels,
      fields,
      ways: transitions.map(({ event, change, button, guard, records, otherwise, to }, id) => ({
        id,
        by: button ? "button" : event ? "event" : "records",
        button: button?.labels ?? {},
        confirm: button?.confirm ?? false,
        question: button?.question ?? [],
        roles: button?.roles ?? [],
        event: event ?? "",
        change: change ? changeDraft(change) : null,
        guard,
        records: records ? recordsDraft(records) : null,
        otherwise: otherwise ?? {},
        to: steps.findIndex((step) => step.key === to),
      })),
      actions: { enter: actionsOf(actions), exit: actionsOf(exit_actions) },
    })),
  };
}

/** The records already tell what is missing: nothing has to be added. */
const hasText = (otherwise: Labels, records: DraftRecords | null) =>
  records !== null && Object.values(otherwise).some((text) => text?.trim());

/** What the server knows. It tells what is missing. */
const buttonOf = ({
  button,
  confirm,
  question,
  roles,
}: Pick<DraftWay, "button" | "confirm" | "question" | "roles">) => ({
  labels: button,
  confirm,
  ...(confirm && question.length > 0 && { question }),
  ...(roles.length > 0 && { roles }),
});

export function definitionOf({ multiple, starts, steps }: WorkflowDraft): WorkflowDefinition {
  return {
    multiple,
    starts: starts.map(({ event, change, guard, follows }) => ({
      event,
      ...(change && { change: changeOf(change) }),
      guard,
      ...(Object.keys(follows).length > 0 && { follows }),
    })),
    steps: steps.map(({ key, labels, fields, ways, actions }) => ({
      key,
      labels,
      fields,
      actions: sentActions(actions.enter),
      ...(actions.exit.length > 0 && { exit_actions: sentActions(actions.exit) }),
      transitions: ways.map(({ by, event, change, guard, records, otherwise, to, ...way }) => ({
        event: by === "event" && event ? event : null,
        ...(by === "event" && change && { change: changeOf(change) }),
        button: by === "button" ? buttonOf(way) : null,
        guard,
        ...(records && { records: recordsOf(records) }),
        otherwise: guard === null && !hasText(otherwise, records) ? null : otherwise,
        to: steps.find(({ id }) => id === to)?.key ?? "",
      })),
    })),
  };
}

export const changedStep = (draft: WorkflowDraft, id: number, more: Partial<DraftStep>) => ({
  ...draft,
  steps: draft.steps.map((step) => (step.id === id ? { ...step, ...more } : step)),
});

export const changedWay = (
  draft: WorkflowDraft,
  step: DraftStep,
  id: number,
  more: Partial<DraftWay>,
) =>
  changedStep(draft, step.id, {
    ways: step.ways.map((way) => (way.id === id ? { ...way, ...more } : way)),
  });

export const changedActions = (
  draft: WorkflowDraft,
  step: DraftStep,
  moment: WorkflowMoment,
  actions: DraftAction[],
) => changedStep(draft, step.id, { actions: { ...step.actions, [moment]: actions } });

export const changedAction = (
  draft: WorkflowDraft,
  step: DraftStep,
  moment: WorkflowMoment,
  id: number,
  more: Partial<DraftAction>,
) =>
  changedActions(
    draft,
    step,
    moment,
    step.actions[moment].map((action) => (action.id === id ? { ...action, ...more } : action)),
  );

/** One place up or down. The server refuses to put it before one that it uses. */
export function movedAction(actions: DraftAction[], id: number, by: -1 | 1): DraftAction[] {
  const from = actions.findIndex((action) => action.id === id);
  const to = from + by;
  if (from < 0 || to < 0 || to >= actions.length) return actions;
  return actions.toSpliced(from, 1).toSpliced(to, 0, actions[from]!);
}

/** Without a step, nor what led to it. */
export const withoutStep = (draft: WorkflowDraft, id: number): WorkflowDraft => ({
  ...draft,
  steps: draft.steps
    .filter((step) => step.id !== id)
    .map((step) => ({ ...step, ways: step.ways.filter(({ to }) => to !== id) })),
});

/** A step just after another one, whose button leads there. */
export function withStep(draft: WorkflowDraft, step: DraftStep, after: number, button: Labels) {
  const place = draft.steps.findIndex(({ id }) => id === after);
  const steps = draft.steps.map((one) =>
    one.id === after ? { ...one, ways: [...one.ways, newWay(one.ways, { by: "button", button, to: step.id })] } : one,
  );
  steps.splice(place + 1, 0, step);
  return { ...draft, steps };
}

/** What is on the right. */
export type Subject =
  | { type: "workflow" }
  | { type: "step"; step: number }
  | { type: "way"; step: number; way: number }
  | { type: "action"; step: number; moment: WorkflowMoment; action: number }
  | { type: "new action"; step: number; moment: WorkflowMoment }
  | { type: "new step" };

/** Where the server has a problem: `definition.steps[1].transitions[0].event`. */
export function subjectOf(field: string, { steps }: WorkflowDraft): Subject {
  const [, place, list, rank] =
    /^definition\.steps\[(\d+)\](?:\.(transitions|actions|exit_actions)\[(\d+)\])?/.exec(field) ??
    [];
  const step = place === undefined ? undefined : steps[Number(place)];
  if (!step) return { type: "workflow" };
  if (list === "transitions") {
    const way = step.ways[Number(rank)];
    if (way) return { type: "way", step: step.id, way: way.id };
  } else if (list) {
    const moment = list === "actions" ? "enter" : "exit";
    const action = step.actions[moment][Number(rank)];
    if (action) return { type: "action", step: step.id, moment, action: action.id };
  }
  return { type: "step", step: step.id };
}
