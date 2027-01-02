/** The boxes of an automation, and what leads from one to another. The server checks the same. */
import type { AutomationBox } from "../../../api/types/AutomationBox.ts";
import type { AutomationWay } from "../../../api/types/AutomationWay.ts";
import type { PresetFill } from "../../../api/types/PresetFill.ts";

/** How the call of a service can lead to another box, in the order of the screen. */
export const OUTCOMES = ["started", "succeeded", "failed"] as const;
export type Outcome = (typeof OUTCOMES)[number];

export const END = "end";

/** The box that comes once a way was taken as many times as it can be. */
export function exitOf(way: AutomationWay | null): string | null {
  const next = way?.limit?.exit;
  return next && next !== END ? next.box : null;
}

/** What leads out of a box, whatever happens. */
const nextOf = (box: AutomationBox): string[] =>
  OUTCOMES.flatMap((outcome) => {
    const way = box[outcome];
    return [way?.to, exitOf(way)].filter((to): to is string => Boolean(to));
  });

/** The same without what is only done a number of times. */
const freelyNextOf = (box: AutomationBox): string[] =>
  OUTCOMES.flatMap((outcome) => {
    const way = box[outcome];
    const to = way?.limit ? exitOf(way) : way?.to;
    return to ? [to] : [];
  });

/** These boxes, and all that something leads to from there. */
function reached(boxes: AutomationBox[], from: string[], next = nextOf): Set<string> {
  const known = new Map(boxes.map((box) => [box.key, box]));
  const found = new Set<string>();
  const left = [...from];
  while (left.length > 0) {
    const box = known.get(left.pop()!);
    if (!box || found.has(box.key)) continue;
    found.add(box.key);
    left.push(...next(box));
  }
  return found;
}

/** Keys of the boxes that nothing leads to: they would never be done. */
export function strays(boxes: AutomationBox[]): string[] {
  const found = reached(boxes, boxes.slice(0, 1).map(({ key }) => key));
  return boxes.map(({ key }) => key).filter((key) => !found.has(key));
}

/** Whether something leads from the end of a box to another one, maybe itself. */
export const leads = (boxes: AutomationBox[], from: AutomationBox, to: string): boolean =>
  reached(boxes, nextOf(from)).has(to);

const changed = (boxes: AutomationBox[], key: string, more: Partial<AutomationBox>) =>
  boxes.map((box) => (box.key === key ? { ...box, ...more } : box));

/** Without what is said of the next times of a way that never goes back any more. */
function settled(boxes: AutomationBox[]): AutomationBox[] {
  for (const box of boxes) {
    for (const outcome of OUTCOMES) {
      const way = box[outcome];
      if (way?.limit && !reached(boxes, [way.to]).has(box.key)) {
        return settled(changed(boxes, box.key, { [outcome]: { to: way.to, limit: null } }));
      }
    }
  }
  return boxes;
}

/** Whether a box would be done again without end if this way led there. */
const comesBack = (boxes: AutomationBox[], from: string, outcome: Outcome, to: string) =>
  reached(changed(boxes, from, { [outcome]: null }), [to], freelyNextOf).has(from);

/**
 * Has a way lead to a box, or nowhere. One that goes back gets a limit, that someone still
 * has to choose.
 */
export function linked(
  boxes: AutomationBox[],
  from: string,
  outcome: Outcome,
  to: string | null,
): AutomationBox[] {
  const before = boxes.find(({ key }) => key === from)?.[outcome];
  const way = to === null ? null : {
    to,
    limit: comesBack(boxes, from, outcome, to)
      ? (before?.limit ?? { max: null, exit: null })
      : null,
  };
  return settled(changed(boxes, from, { [outcome]: way }));
}

/** Where a way that goes back can lead once it was taken enough: never back again. */
export const exitsOf = (boxes: AutomationBox[], from: string, outcome: Outcome): string[] =>
  boxes.map(({ key }) => key).filter((key) => !comesBack(boxes, from, outcome, key));

export function limited(
  boxes: AutomationBox[],
  from: string,
  outcome: Outcome,
  limit: Partial<NonNullable<AutomationWay["limit"]>>,
): AutomationBox[] {
  const way = boxes.find(({ key }) => key === from)?.[outcome];
  if (!way) return boxes;
  const whole = { max: null, exit: null, ...way.limit, ...limit };
  return settled(changed(boxes, from, { [outcome]: { ...way, limit: whole } }));
}

export const changedBox = (
  boxes: AutomationBox[],
  key: string,
  more: Partial<Pick<AutomationBox, "context" | "values" | "find_first">>,
) => changed(boxes, key, more);

/** Without a box, nor what led to it. */
export function withoutBox(boxes: AutomationBox[], gone: string): AutomationBox[] {
  const left = boxes.filter(({ key }) => key !== gone);
  return settled(
    left.map((box) => {
      const ways = OUTCOMES.map((outcome) => {
        const way = box[outcome];
        if (!way || way.to === gone) return [outcome, null];
        // It has to be chosen again.
        if (exitOf(way) === gone) return [outcome, { ...way, limit: { ...way.limit!, exit: null } }];
        return [outcome, way];
      });
      return { ...box, ...Object.fromEntries(ways) };
    }),
  );
}

/** The key of the next box: `box_1`, that nobody has to type. */
function nextKey(boxes: AutomationBox[]): string {
  const taken = boxes.map(({ key }) => key);
  let rank = boxes.length + 1;
  while (taken.includes(`box_${rank}`)) rank++;
  return `box_${rank}`;
}

export const newBox = (
  boxes: AutomationBox[],
  call: Pick<AutomationBox, "service" | "context" | "values">,
): AutomationBox => ({
  key: nextKey(boxes),
  ...call,
  started: null,
  succeeded: null,
  failed: null,
});

/** The first thing that leads nowhere yet: what one adds usually comes after a success. */
export const freeOutcome = (box: AutomationBox): Outcome | null =>
  (["succeeded", "failed", "started"] as const).find((outcome) => !box[outcome]) ?? null;

/** Has it start there. */
export const startingAt = (boxes: AutomationBox[], first: string): AutomationBox[] => [
  ...boxes.filter(({ key }) => key === first),
  ...boxes.filter(({ key }) => key !== first),
];

/** What a value is made of: `record.fields.name`, `made.box_1`. */
function sourcesIn(fill: PresetFill): string[] {
  const holes = (parts: Extract<PresetFill, { mode: "text" }>["text"]) =>
    parts.flatMap((part) => ("hole" in part ? [part.hole.source] : []));
  switch (fill.mode) {
    case "copy":
    case "days_after":
    case "link":
      return [fill.source];
    case "text":
      return holes(fill.text);
    case "cases":
      return [...fill.cases.flatMap(({ text }) => holes(text)), ...holes(fill.otherwise)];
    default:
      return [];
  }
}

/** Keys of the boxes whose result this one uses. */
const usedBy = (box: AutomationBox): string[] => [
  ...new Set(
    Object.values(box.values)
      .flatMap((fill) => (fill ? sourcesIn(fill) : []))
      .flatMap((source) => /^(?:made|result)\.([^.]+)/.exec(source)?.[1] ?? []),
  ),
];

/**
 * Those of them that may have given nothing: one can come here without going through their
 * success.
 */
export function unsureOf(boxes: AutomationBox[], box: AutomationBox): string[] {
  const first = boxes[0]?.key;
  return usedBy(box).filter((used) => {
    const without = changed(boxes, used, { succeeded: null });
    return first !== undefined && reached(without, [first]).has(box.key);
  });
}
