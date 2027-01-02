/** An automation while someone sets it. */
import type { Automation } from "../../../api/types/Automation.ts";
import type { AutomationBox } from "../../../api/types/AutomationBox.ts";
import type { Labels } from "../../../api/types/Labels.ts";
import { changeDraft, changeOf } from "../change.ts";
import { type DraftStart, newStart } from "../draft.ts";
import type { Places } from "../drawing.ts";
import { changedBox, type Outcome, OUTCOMES } from "./graph.ts";

export interface Draft {
  labels: Labels;
  starts: DraftStart[];
  /** The first one is where it starts. */
  boxes: AutomationBox[];
  /** Of those that someone moved. */
  places: Places;
}

/** What is chosen: the whole automation, or a box, maybe with one of its arrows. */
export type Subject =
  | { type: "automation" }
  | { type: "new box" }
  | { type: "box"; box: string; outcome: Outcome | null };

/** A box, or one of its arrows. */
export interface Spot {
  box: string;
  outcome: Outcome | null;
}

export const EMPTY: Draft = { labels: {}, starts: [newStart([])], boxes: [], places: {} };

/** A new one, for whoever comes from what should start it. */
export const startedBy = (event: string | null): Draft =>
  event ? { ...EMPTY, starts: [{ ...newStart([]), event }] } : EMPTY;

export const draftOf = ({
  labels,
  definition: { starts, boxes },
  places,
}: Pick<Automation, "labels" | "definition" | "places">): Draft => ({
  labels,
  starts: starts.map(({ event, change, guard, follows }, id) => ({
    id,
    event,
    change: change ? changeDraft(change) : null,
    guard,
    follows: follows ?? {},
  })),
  boxes,
  places,
});

export const definitionOf = ({ starts, boxes }: Draft): Automation["definition"] => ({
  starts: starts.map(({ event, change, guard, follows }) => ({
    event,
    ...(change && { change: changeOf(change) }),
    guard,
    ...(Object.keys(follows).length > 0 && { follows }),
  })),
  boxes,
});

/** Where the guard being made goes: a start, or a case of the text of a field. */
export type GuardPlace = { start: number } | { box: string; field: string; rank: number };

export function withGuard(draft: Draft, target: GuardPlace, guard: string): Draft {
  if ("start" in target) {
    const starts = draft.starts.map((one) => (one.id === target.start ? { ...one, guard } : one));
    return { ...draft, starts };
  }
  const values = draft.boxes.find(({ key }) => key === target.box)?.values;
  const fill = values?.[target.field];
  if (fill?.mode !== "cases") return draft;
  const cases = fill.cases.map((one, rank) => (rank === target.rank ? { ...one, guard } : one));
  const changed = { ...values, [target.field]: { ...fill, cases } };
  return { ...draft, boxes: changedBox(draft.boxes, target.box, { values: changed }) };
}

/** What the server refuses, by where it says that it is. */
export function placeOf(field: string | null | undefined, boxes: AutomationBox[]): Spot | null {
  const found = /^definition\.boxes\[(\d+)\](?:\.(\w+))?/.exec(field ?? "");
  const box = found && boxes[Number(found[1])];
  if (!box) return null;
  return { box: box.key, outcome: OUTCOMES.find((one) => one === found[2]) ?? null };
}
