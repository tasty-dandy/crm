/** A workflow while someone sets it. */
import type { Labels } from "../../api/types/Labels.ts";
import type { PresetFill } from "../../api/types/PresetFill.ts";
import type { TextPart } from "../../api/types/TextPart.ts";
import type { Workflow } from "../../api/types/Workflow.ts";
import type { WorkflowAction } from "../../api/types/WorkflowAction.ts";
import type { WorkflowAsked } from "../../api/types/WorkflowAsked.ts";
import type { WorkflowMatch } from "../../api/types/WorkflowMatch.ts";
import type { WorkflowDelayUnit } from "../../api/types/WorkflowDelayUnit.ts";
import type { WorkflowDefinition } from "../../api/types/WorkflowDefinition.ts";
import type { WorkflowBound } from "../../api/types/WorkflowBound.ts";
import type { WorkflowExpiration } from "../../api/types/WorkflowExpiration.ts";
import type { WorkflowMoment } from "../../api/types/WorkflowMoment.ts";
import type { WorkflowQuantity } from "../../api/types/WorkflowQuantity.ts";
import type { WorkflowRecords } from "../../api/types/WorkflowRecords.ts";
import type { WorkflowTransition } from "../../api/types/WorkflowTransition.ts";
import { changeDraft, changeOf, type DraftChange } from "./change.ts";
import type { Places } from "./drawing.ts";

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

/** What a case waits for, among the records of the workflow. */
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

/** Where something leads, and when. The first one that is met is taken. */
export interface DraftCase {
  /** Among those of the same event. */
  id: number;
  change: DraftChange | null;
  guard: string | null;
  records: DraftRecords | null;
  /** What it tells on its own. `null`: the same as the event. */
  told: Labels | null;
  /** `id` of a step. `null` until it is chosen. */
  to: number | null;
}

/** Something that can happen at a step. Two of them are never about the same event. */
export interface DraftEvent {
  id: number;
  /** `records`: by itself, once they are ready. */
  by: "button" | "event" | "records";
  /** Of a button that has several cases, once it is saved. */
  key: string;
  button: Labels;
  confirm: boolean;
  question: TextPart[];
  /** Their ids. Without any, those who can change the record. */
  roles: string[];
  /** The fields that a button has people fill in first. */
  asks: WorkflowAsked[];
  event: string;
  /** By type of the record that it comes from: where the one that advances is. */
  follows: Record<string, string>;
  /** Instead: the field of the event, and the one that has the same value. */
  matches: WorkflowMatch | null;
  /** What people read when no case is met. */
  otherwise: Labels;
  /** In the order that they are tried. None at all when the steps that they led to are gone. */
  cases: DraftCase[];
}

/** When the actions of a step are done, in this order. */
export const MOMENTS = ["enter", "during", "exit"] as const satisfies WorkflowMoment[];
/** Where the server has those of each moment. */
export const LISTS = {
  enter: "actions",
  during: "timed_actions",
  exit: "exit_actions",
} as const satisfies Record<WorkflowMoment, string>;

/** How long after the record entered the step. `null` until it is typed. */
export interface DraftDelay {
  amount: number | null;
  unit: WorkflowDelayUnit;
}

/** The call of a service on entering a step, while the record is there, or on leaving it. */
export interface DraftAction {
  /** Among those of the same list. */
  id: number;
  /** Among those of the workflow: the next ones name the record that it makes so. */
  key: string;
  service: string;
  context: Record<string, string>;
  guard: string | null;
  /** Of what is done during the step only. */
  after?: DraftDelay;
  /** Uses the record that is the same, rather than making another one. */
  find_first?: boolean;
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
  events: DraftEvent[];
  /** Those that are done during it are not in the order of time: see `inTime`. */
  actions: Record<WorkflowMoment, DraftAction[]>;
  expiration: DraftExpiration;
  /** How long it is normal to stay there. Nothing is told as late without an amount. */
  normal: DraftDelay;
}

/** When a record leaves a step by itself, and where it goes then. */
export interface DraftExpiration {
  /** `null`: never. */
  amount: number | null;
  unit: WorkflowDelayUnit;
  /** `id` of a step. `null` until it is chosen. */
  to: number | null;
}

export interface WorkflowDraft {
  labels: Labels;
  multiple: boolean;
  starts: DraftStart[];
  /** The first one is where it starts. */
  steps: DraftStep[];
  /** Of the steps that someone moved, by key. */
  places: Places;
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

const NO_LIMIT: DraftDelay = { amount: null, unit: "day" };

const NEVER: DraftExpiration = { amount: null, unit: "day", to: null };

/** Whether a record leaves a step by itself. */
export const expires = ({ expiration }: DraftStep) => expiration.amount !== null;

export const newStep = (steps: DraftStep[]): DraftStep => ({
  id: nextId(steps),
  key: "",
  saved: false,
  labels: {},
  fields: [],
  events: [],
  actions: { enter: [], during: [], exit: [] },
  expiration: NEVER,
  normal: NO_LIMIT,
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

export const newCase = (cases: DraftCase[], more: Partial<DraftCase> = {}): DraftCase => ({
  id: nextId(cases),
  change: null,
  guard: null,
  records: null,
  told: null,
  to: null,
  ...more,
});

/** Something more that can happen, whose only case is still to be set. */
export const newEvent = (events: DraftEvent[], more: Partial<DraftEvent> = {}): DraftEvent => ({
  id: nextId(events),
  by: "event",
  key: "",
  button: {},
  confirm: false,
  question: [],
  roles: [],
  asks: [],
  event: "",
  follows: {},
  matches: null,
  otherwise: {},
  cases: [newCase([])],
  ...more,
});

/** The key of the next action: `action_1`, that nobody has to type. */
function nextKey({ steps }: WorkflowDraft): string {
  const taken = steps.flatMap(({ actions }) =>
    MOMENTS.flatMap((moment) => actions[moment].map(({ key }) => key)),
  );
  let rank = taken.length + 1;
  while (taken.includes(`action_${rank}`)) rank++;
  return `action_${rank}`;
}

export const newAction = (
  draft: WorkflowDraft,
  others: DraftAction[],
  more: Pick<DraftAction, "service" | "context" | "values" | "after">,
): DraftAction => ({ id: nextId(others), key: nextKey(draft), guard: null, ...more });

const actionsOf = (actions: WorkflowAction[] = []): DraftAction[] =>
  actions.map((action, id) => ({ ...action, id }));

/** The server tells that it is missing. */
const sentDelay = ({ amount, unit }: DraftDelay) => ({
  amount: Number.isInteger(amount) ? amount : null,
  unit,
});

const sentActions = (actions: DraftAction[]): WorkflowAction[] =>
  actions.map(({ key, service, context, guard, after, find_first, values }) => ({
    key,
    service,
    context,
    guard,
    ...(after && { after: sentDelay(after) }),
    ...(find_first && { find_first }),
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

const hasText = (labels: Labels) => Object.values(labels).some((text) => text?.trim());
const same = (one: Labels, other: Labels) => JSON.stringify(one) === JSON.stringify(other);

/** It is met whatever the record is. */
export const isPlain = ({ change, guard, records }: DraftCase) =>
  change === null && guard === null && records === null;
/** It expects something that can be told. */
const expects = ({ guard, records }: DraftCase) => guard !== null || records !== null;

/** The last of several cases, for when no other is met. */
export const isOtherwise = ({ cases }: DraftEvent, one: DraftCase) =>
  cases.length > 1 && one === cases.at(-1) && isPlain(one);

/** Whether someone can press it for nothing. */
export const canDoNothing = ({ by, cases }: DraftEvent) =>
  by === "button" ? !cases.some(isPlain) && cases.some(expects) : cases.some(expects);

/** The transitions of a step, by what happens. */
function eventsOf(
  transitions: WorkflowTransition[],
  steps: WorkflowDefinition["steps"],
): DraftEvent[] {
  const events: DraftEvent[] = [];
  const sentences = new Map<DraftCase, Labels>();
  for (const { event, follows, matches, change, button, guard, records, otherwise, to } of transitions) {
    const by = button ? "button" : event ? "event" : "records";
    const key = button?.key ?? "";
    let its = events.find(
      (one) => one.by === by && (by === "button" ? key && one.key === key : one.event === (event ?? "")),
    );
    if (!its) {
      its = newEvent(events, {
        by,
        key,
        button: button?.labels ?? {},
        confirm: button?.confirm ?? false,
        question: button?.question ?? [],
        roles: button?.roles ?? [],
        asks: button?.asks ?? [],
        event: event ?? "",
        follows: follows ?? {},
        matches: matches ?? null,
        cases: [],
      });
      events.push(its);
    }
    const one = newCase(its.cases, {
      change: change ? changeDraft(change) : null,
      guard,
      records: records ? recordsDraft(records) : null,
      to: steps.findIndex((step) => step.key === to),
    });
    its.cases.push(one);
    sentences.set(one, otherwise ?? {});
    if (!hasText(its.otherwise) && otherwise) its.otherwise = otherwise;
  }
  for (const { by, otherwise, cases } of events) {
    for (const one of cases) {
      const own = sentences.get(one)!;
      if (by !== "button" && expects(one) && !same(own, otherwise)) one.told = own;
    }
  }
  return events;
}

/** The server knows one rank for each case, and one for an event without any. */
const sizeOf = ({ cases }: DraftEvent) => Math.max(1, cases.length);

/** The rank of the first case of an event, among the transitions of the step. */
export function rankOf({ events }: DraftStep, id: number): number {
  const before = events.slice(0, events.findIndex((event) => event.id === id));
  return before.reduce((rank, event) => rank + sizeOf(event), 0);
}

/** The event that has a transition. */
const eventAt = ({ events }: DraftStep, rank: number) =>
  events.find((event, place) => {
    const before = events.slice(0, place).reduce((all, one) => all + sizeOf(one), 0);
    return rank >= before && rank < before + sizeOf(event);
  });

export function draftOf({
  labels,
  definition,
  places = {},
}: Pick<Workflow, "labels" | "definition"> & Partial<Pick<Workflow, "places">>): WorkflowDraft {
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
    steps: steps.map(({ key, labels, fields, transitions, actions, timed_actions, exit_actions, expiration, normal }, id) => ({
      id,
      key,
      saved: true,
      labels,
      fields,
      events: eventsOf(transitions, steps),
      actions: {
        enter: actionsOf(actions),
        during: actionsOf(timed_actions),
        exit: actionsOf(exit_actions),
      },
      expiration: expiration
        ? { ...expiration.after, to: steps.findIndex((step) => step.key === expiration.to) }
        : NEVER,
      normal: normal ?? NO_LIMIT,
    })),
    places,
  };
}

/** As it was saved, under the numbers that its steps have in what was sent. */
export function savedDraft({ steps: sent }: WorkflowDraft, workflow: Parameters<typeof draftOf>[0]) {
  const saved = draftOf(workflow);
  if (sent.length !== saved.steps.length) return saved;
  const idOf = (place: number | null) => (place === null ? null : (sent[place]?.id ?? place));
  const steps = saved.steps.map((step) => ({
    ...step,
    id: idOf(step.id)!,
    events: step.events.map((event) => ({
      ...event,
      cases: event.cases.map((one) => ({ ...one, to: idOf(one.to) })),
    })),
    expiration: { ...step.expiration, to: idOf(step.expiration.to) },
  }));
  return { ...saved, steps };
}

/** What the server knows. It tells what is missing. */
const buttonOf = ({ button, confirm, question, roles, asks }: DraftEvent, key: string) => ({
  ...(key && { key }),
  labels: button,
  confirm,
  ...(confirm && question.length > 0 && { question }),
  ...(roles.length > 0 && { roles }),
  ...(asks.length > 0 && { asks }),
});

function expirationOf({ expiration }: DraftStep, steps: DraftStep[]): WorkflowExpiration {
  const { amount, unit, to } = expiration;
  return {
    after: sentDelay({ amount, unit }),
    to: steps.find(({ id }) => id === to)?.key ?? "",
  };
}

/** Each case of what happens at a step, one after the other. */
function transitionsOf({ events }: DraftStep, steps: DraftStep[]): WorkflowTransition[] {
  const taken = new Set(events.map(({ key }) => key));
  const nextButton = () => {
    let rank = 1;
    while (taken.has(`button_${rank}`)) rank++;
    taken.add(`button_${rank}`);
    return `button_${rank}`;
  };
  return events.flatMap((its) => {
    const { by, event, follows, matches, otherwise, cases } = its;
    const leads = Object.keys(follows).length > 0;
    // Its cases are only known to be together by its key.
    const key = by === "button" && cases.length > 1 ? its.key || nextButton() : "";
    const waits = canDoNothing(its);
    // The server refuses an event that leads nowhere.
    return (cases.length > 0 ? cases : [newCase([])]).map((one) => {
      const sentence = one.told ?? otherwise;
      const tells = waits && hasText(sentence) && (by === "button" || expects(one));
      return {
        event: by === "event" && event ? event : null,
        ...(by === "event" && leads && { follows }),
        ...(by === "event" && matches && { matches }),
        ...(by === "event" && one.change && { change: changeOf(one.change) }),
        button: by === "button" ? buttonOf(its, key) : null,
        guard: one.guard,
        ...(one.records && { records: recordsOf(one.records) }),
        otherwise: tells ? sentence : null,
        to: steps.find(({ id }) => id === one.to)?.key ?? "",
      };
    });
  });
}

export function definitionOf({ multiple, starts, steps }: WorkflowDraft): WorkflowDefinition {
  return {
    multiple,
    starts: starts.map(({ event, change, guard, follows }) => ({
      event,
      ...(change && { change: changeOf(change) }),
      guard,
      ...(Object.keys(follows).length > 0 && { follows }),
    })),
    steps: steps.map((step) => {
      const { key, labels, fields, actions } = step;
      return {
      key,
      labels,
      fields,
      actions: sentActions(actions.enter),
      ...(actions.during.length > 0 && { timed_actions: sentActions(actions.during) }),
      ...(actions.exit.length > 0 && { exit_actions: sentActions(actions.exit) }),
      transitions: transitionsOf(step, steps),
      ...(expires(step) && { expiration: expirationOf(step, steps) }),
      ...(step.normal.amount !== null && { normal: sentDelay(step.normal) }),
      };
    }),
  };
}

export const changedStep = (draft: WorkflowDraft, id: number, more: Partial<DraftStep>) => ({
  ...draft,
  steps: draft.steps.map((step) => (step.id === id ? { ...step, ...more } : step)),
});

export const changedEvent = (
  draft: WorkflowDraft,
  step: DraftStep,
  id: number,
  more: Partial<DraftEvent>,
) =>
  changedStep(draft, step.id, {
    events: step.events.map((event) => (event.id === id ? { ...event, ...more } : event)),
  });

/** The cases of an event once one of them is changed. */
export const changedCase = (
  { cases }: DraftEvent,
  id: number,
  more: Partial<DraftCase>,
): Pick<DraftEvent, "cases"> => ({
  cases: inOrder(cases.map((one) => (one.id === id ? { ...one, ...more } : one))),
});

/** The one without a guard goes last: after it, no other would ever be tried. */
function inOrder(cases: DraftCase[]): DraftCase[] {
  const plain = cases.filter(isPlain);
  return plain.length === 1 ? [...cases.filter((one) => !isPlain(one)), ...plain] : cases;
}

/** One more case: before « otherwise », that stays the last one. */
export function addedCase(event: DraftEvent, more: Partial<DraftCase> = {}): Pick<DraftEvent, "cases"> {
  const { cases } = event;
  const last = cases.at(-1);
  const place = last && isPlain(last) ? cases.length - 1 : cases.length;
  return { cases: cases.toSpliced(place, 0, newCase(cases, more)) };
}

/** Whether a case can be tried earlier or later. */
export function canMove(event: DraftEvent, id: number, by: -1 | 1): boolean {
  const from = event.cases.findIndex((one) => one.id === id);
  const [one, other] = [event.cases[from], event.cases[from + by]];
  return !!one && !!other && !isOtherwise(event, one) && !isOtherwise(event, other);
}

export function movedCase(event: DraftEvent, id: number, by: -1 | 1): Pick<DraftEvent, "cases"> {
  const { cases } = event;
  if (!canMove(event, id, by)) return { cases };
  const from = cases.findIndex((one) => one.id === id);
  return { cases: cases.toSpliced(from, 1).toSpliced(from + by, 0, cases[from]!) };
}

/** What it is about, if that is not already at the step: a button is never the same one. */
export const eventLike = (
  { events }: DraftStep,
  { by, event }: Pick<DraftEvent, "by" | "event">,
) => (by === "button" ? undefined : events.find((one) => one.by === by && one.event === event));

/** The steps where a record can go from this one, whatever happens. */
export const nextOf = (step: DraftStep): number[] =>
  [
    ...step.events.flatMap(({ cases }) => cases.map(({ to }) => to)),
    ...(expires(step) ? [step.expiration.to] : []),
  ].filter((to) => to !== null);

/** Those that no record can ever reach. The server refuses to save them. */
export function aloneIn({ steps }: WorkflowDraft): Set<number> {
  const alone = new Set(steps.map(({ id }) => id));
  const next = steps.slice(0, 1).map(({ id }) => id);
  while (next.length > 0) {
    const id = next.pop()!;
    if (!alone.delete(id)) continue;
    next.push(...nextOf(steps.find((step) => step.id === id)!));
  }
  return alone;
}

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

/** To compare two of them, as the server does. */
const minutesOf = (after: DraftDelay | undefined) =>
  (after?.amount ?? 0) * { minute: 1, hour: 60, day: 24 * 60 }[after?.unit ?? "day"];

/** The actions of a step as they are done. Those of a same time keep their order. */
export const inTime = (actions: DraftAction[]): DraftAction[] =>
  actions.toSorted((one, other) => minutesOf(one.after) - minutesOf(other.after));

/** The one that it changes places with. None before or after it, or at another time. */
export function neighbourOf(actions: DraftAction[], id: number, by: -1 | 1): DraftAction | undefined {
  const sorted = inTime(actions);
  const from = sorted.findIndex((action) => action.id === id);
  const [one, other] = [sorted[from], sorted[from + by]];
  return one && other && minutesOf(one.after) === minutesOf(other.after) ? other : undefined;
}

/** One place up or down. The server refuses to put it before one that it uses. */
export function movedAction(actions: DraftAction[], id: number, by: -1 | 1): DraftAction[] {
  const other = neighbourOf(actions, id, by);
  const one = actions.find((action) => action.id === id);
  if (!one || !other) return actions;
  return actions.map((action) => (action === one ? other : action === other ? one : action));
}

/**
 * Without a step, nor the cases that led to it. What happened there stays, even without any case:
 * it is for people to tell where it leads now.
 */
export const withoutStep = (draft: WorkflowDraft, id: number): WorkflowDraft => ({
  ...draft,
  steps: draft.steps
    .filter((step) => step.id !== id)
    .map((step) => ({
      ...step,
      events: step.events.map((event) => ({
        ...event,
        cases: event.cases.filter(({ to }) => to !== id),
      })),
      expiration: step.expiration.to === id ? { ...step.expiration, to: null } : step.expiration,
    })),
});

/** With the box of a new step there. The others stay where they were seen, or were moved since. */
export function placedAt(
  draft: WorkflowDraft,
  id: number,
  place: Places[string],
  seen: Places,
): WorkflowDraft {
  const added = draft.steps.find((step) => step.id === id)!.key;
  const all = { ...seen, ...draft.places, [added]: place };
  const places = Object.fromEntries(
    draft.steps.flatMap(({ key }) => (all[key] ? [[key, all[key]]] : [])),
  );
  return { ...draft, places };
}

/** What has a record go from a step to another one, when someone draws an arrow between them. */
export type Cause =
  /** Something that can already happen there. */
  | { by: "event"; event: number }
  | { by: "expiration"; after: DraftDelay };

/** Whether a step can expire towards this one: once, and never to itself. */
export const canExpire = (step: DraftStep, to: number) => !expires(step) && to !== step.id;

/** One more way out of what happens: the one that led nowhere yet, or another case. */
export function withWay(
  event: DraftEvent,
  to: number,
  records: DraftRecords | null,
): Pick<DraftEvent, "cases"> {
  const empty = event.cases.find((one) => one.to === null);
  if (empty) return changedCase(event, empty.id, { to });
  return addedCase(event, { to, records: event.by === "records" ? records : null });
}

/** Where something already leads without any guard. Another arrow for it then needs one. */
export const unguardedWay = ({ cases }: DraftEvent): DraftCase | undefined =>
  cases.some(({ to }) => to === null) ? undefined : cases.findLast(isPlain);

/** Which of the two arrows has the guard: the one just drawn, or the one that was there. */
export type Guarded = "new" | "there";

/** With another way out of what already leads somewhere, and the case that the guard is for. */
export function withGuardedWay(
  event: DraftEvent,
  to: number,
  guard: string | null,
  which: Guarded,
): { event: DraftEvent; guarded: number } {
  const added = newCase(event.cases, { to });
  const there = unguardedWay(event);
  const others = event.cases.filter((one) => one !== there);
  const [first, last] = which === "new" ? [added, there!] : [there!, added];
  return {
    event: { ...event, cases: [...others, { ...first, guard }, last] },
    guarded: first.id,
  };
}

/** With an arrow more, and what is to set then. */
export function linked(
  draft: WorkflowDraft,
  step: DraftStep,
  to: number,
  cause: Cause,
  records: DraftRecords | null,
): { draft: WorkflowDraft; subject: Subject } {
  if (cause.by === "expiration") {
    return {
      draft: changedStep(draft, step.id, { expiration: { ...cause.after, to } }),
      subject: { type: "expiration", step: step.id },
    };
  }
  const subjectAt = (event: number): Subject => ({ type: "event", step: step.id, event });
  const event = step.events.find(({ id }) => id === cause.event)!;
  return {
    draft: changedEvent(draft, step, event.id, withWay(event, to, records)),
    subject: subjectAt(event.id),
  };
}

/** One way out of a step: a case of something that happens there, or its expiration. */
export type Exit = { event: number; case: number } | "expiration";

/** Without an arrow. What happens goes with the last of its own. */
export function withoutExit(draft: WorkflowDraft, id: number, exit: Exit): WorkflowDraft {
  const step = draft.steps.find((one) => one.id === id);
  if (!step) return draft;
  if (exit === "expiration") return changedStep(draft, id, { expiration: NEVER });
  return changedStep(draft, id, {
    events: step.events.flatMap((event) => {
      if (event.id !== exit.event) return [event];
      const cases = event.cases.filter((one) => one.id !== exit.case);
      return cases.length > 0 ? [{ ...event, cases }] : [];
    }),
  });
}

/** What is on the right. */
export type Subject =
  | { type: "workflow" }
  | { type: "step"; step: number }
  | { type: "event"; step: number; event: number }
  /** Set with the rest of the step. */
  | { type: "expiration"; step: number }
  | { type: "new event"; step: number }
  | { type: "action"; step: number; moment: WorkflowMoment; action: number }
  | { type: "new action"; step: number; moment: WorkflowMoment }
  /** `at`: where its box goes on the schema, among those that are seen there. */
  | { type: "new step"; at?: { place: Places[string]; places: Places } };

/** What to show again with a change that is undone: not the form of what is no longer there. */
export function settledIn({ steps }: WorkflowDraft, subject: Subject): Subject {
  if (subject.type === "new step") return { type: "step", step: steps[0]!.id };
  if (subject.type === "new event" || subject.type === "new action") {
    return { type: "step", step: subject.step };
  }
  return subject;
}

/** Where the server has a problem: `definition.steps[1].transitions[0].event`. */
export function subjectOf(field: string, { steps }: WorkflowDraft): Subject {
  const [, place, list, rank] =
    /^definition\.steps\[(\d+)\](?:\.(transitions|actions|timed_actions|exit_actions)\[(\d+)\])?/.exec(field) ??
    [];
  const step = place === undefined ? undefined : steps[Number(place)];
  if (!step) return { type: "workflow" };
  if (list === "transitions") {
    const event = eventAt(step, Number(rank));
    if (event) return { type: "event", step: step.id, event: event.id };
  } else if (list) {
    const moment = MOMENTS.find((one) => LISTS[one] === list)!;
    const action = step.actions[moment][Number(rank)];
    if (action) return { type: "action", step: step.id, moment, action: action.id };
  }
  return { type: "step", step: step.id };
}
