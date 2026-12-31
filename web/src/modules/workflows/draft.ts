/** A workflow while someone sets it. */
import type { Labels } from "../../api/types/Labels.ts";
import type { Workflow } from "../../api/types/Workflow.ts";
import type { WorkflowDefinition } from "../../api/types/WorkflowDefinition.ts";
import { changeDraft, changeOf, type DraftChange } from "./change.ts";

export interface DraftStart {
  /** Only here, to tell them apart. */
  id: number;
  /** Empty until it is chosen. */
  event: string;
  /** What must have changed. `null` when anything will do. */
  change: DraftChange | null;
  guard: string | null;
}

export interface DraftWay {
  id: number;
  by: "button" | "event";
  button: Labels;
  confirm: boolean;
  event: string;
  change: DraftChange | null;
  guard: string | null;
  otherwise: Labels;
  /** `id` of a step. `null` until it is chosen. */
  to: number | null;
}

export interface DraftStep {
  id: number;
  key: string;
  /** Its key never changes any more. */
  saved: boolean;
  labels: Labels;
  fields: string[];
  ways: DraftWay[];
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
});

export const newStep = (steps: DraftStep[]): DraftStep => ({
  id: nextId(steps),
  key: "",
  saved: false,
  labels: {},
  fields: [],
  ways: [],
});

export const newWay = (ways: DraftWay[], more: Partial<DraftWay> = {}): DraftWay => ({
  id: nextId(ways),
  by: "event",
  button: {},
  confirm: false,
  event: "",
  change: null,
  guard: null,
  otherwise: {},
  to: null,
  ...more,
});

export function draftOf({ labels, definition }: Pick<Workflow, "labels" | "definition">): WorkflowDraft {
  const { multiple, starts, steps } = definition;
  return {
    labels,
    multiple,
    starts: starts.map(({ event, change, guard }, id) => ({
      id,
      event,
      change: change ? changeDraft(change) : null,
      guard,
    })),
    steps: steps.map(({ key, labels, fields, transitions }, id) => ({
      id,
      key,
      saved: true,
      labels,
      fields,
      ways: transitions.map(({ event, change, button, guard, otherwise, to }, id) => ({
        id,
        by: button ? "button" : "event",
        button: button?.labels ?? {},
        confirm: button?.confirm ?? false,
        event: event ?? "",
        change: change ? changeDraft(change) : null,
        guard,
        otherwise: otherwise ?? {},
        to: steps.findIndex((step) => step.key === to),
      })),
    })),
  };
}

/** What the server knows. It tells what is missing. */
export function definitionOf({ multiple, starts, steps }: WorkflowDraft): WorkflowDefinition {
  return {
    multiple,
    starts: starts.map(({ event, change, guard }) => ({
      event,
      ...(change && { change: changeOf(change) }),
      guard,
    })),
    steps: steps.map(({ key, labels, fields, ways }) => ({
      key,
      labels,
      fields,
      transitions: ways.map(({ by, button, confirm, event, change, guard, otherwise, to }) => ({
        event: by === "event" && event ? event : null,
        ...(by === "event" && change && { change: changeOf(change) }),
        button: by === "button" ? { labels: button, confirm } : null,
        guard,
        otherwise: guard === null ? null : otherwise,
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
  | { type: "new step" };

/** Where the server has a problem: `definition.steps[1].transitions[0].event`. */
export function subjectOf(field: string, { steps }: WorkflowDraft): Subject {
  const [, step, way] = /^definition\.steps\[(\d+)\](?:\.transitions\[(\d+)\])?/.exec(field) ?? [];
  const found = step === undefined ? undefined : steps[Number(step)];
  if (!found) return { type: "workflow" };
  const passage = way === undefined ? undefined : found.ways[Number(way)];
  return passage
    ? { type: "way", step: found.id, way: passage.id }
    : { type: "step", step: found.id };
}
