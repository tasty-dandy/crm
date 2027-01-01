/** What the screens say of a workflow, with the names of what it uses. */
import type { FollowedTotal } from "../../api/types/FollowedTotal.ts";
import type { StructureTable } from "../../api/types/StructureTable.ts";
import type { WidgetObject } from "../../api/types/WidgetObject.ts";
import type { WorkflowEvent } from "../../api/types/WorkflowEvent.ts";
import type { WorkflowUnmet } from "../../api/types/WorkflowUnmet.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { number } from "../../i18n/words.ts";
import { countOf } from "../schemas/objects/model.ts";
import type { Known as Values } from "../guards/definition.ts";
import { changeText, type DraftChange } from "./change.ts";
import { objectText } from "./actions.ts";
import type { DraftRecords, DraftStart, DraftWay } from "./draft.ts";

export interface Known {
  events: WorkflowEvent[];
  guards: { key: string; labels: WorkflowEvent["labels"] }[];
  /** What the records have, for the changes of them. */
  values: Values;
  /** What they are called, for the records that a way waits for. */
  objects?: WidgetObject[];
}

/** « Compte · Création ». Its key for someone who does not see it any more. */
export function eventText({ events }: Pick<Known, "events">, name: string): string {
  if (!name) return t.workflows.toChoose;
  const event = events.find((one) => one.name === name);
  return event ? t.workflows.eventOf(named(event.object), named(event.labels)) : name;
}

/** What must have changed says enough: the event is always the same one. */
const happening = (known: Known, event: string, change: DraftChange | null) =>
  change
    ? changeText(known.values, event.slice(0, event.lastIndexOf(".")), change)
    : eventText(known, event);

const guardText = ({ guards }: Known, guard: string | null) => {
  if (guard === null) return t.workflows.toChoose;
  const found = guards.find(({ key }) => key === guard);
  return found ? named(found.labels) : guard;
};

const withGuard = (known: Known, what: string, guard: string | null) =>
  guard === null ? what : t.workflows.ifMet(what, guardText(known, guard));

/** « au moins 1 000 ». */
export const boundText = ({ is, value }: Pick<FollowedTotal, "is" | "value">) =>
  [t.workflows.records.bounds[is], number(value)] as const;

/** What lacked when someone forced a step. It names no record. */
export function unmetText({ guard, records }: WorkflowUnmet): string {
  const texts = t.workflows.force;
  const { all, met, expected, total, names } = records ?? {};
  return [
    ...(guard ? [texts.guard(named(guard))] : []),
    ...(expected && names
      ? [
          `${named(names)}${t.common.colon}${t.workflows.records.progress(met!, all!, named(expected.guard))}`,
          expected.quantity === "at_least"
            ? t.workflows.records.expected.at_least(expected.least ?? 1)
            : t.workflows.records.expected[expected.quantity],
        ]
      : []),
    ...(total ? [texts.total(named(total.field), ...boundText(total))] : []),
  ].join(" ");
}

/** « Ticket : toutes « Est clôturé » ». */
function recordsExpected(known: Known, records: DraftRecords): string {
  const texts = t.workflows.records;
  const { object, quantity, least, guard, field, is, value } = records;
  const objects = known.objects ?? [];
  const information = objects.find((one) => one.object === object)?.information ?? [];
  const labels = information.find(({ key }) => key === field)?.labels;
  const what = guardText(known, guard);
  return texts.of(object ? objectText(objects, object) : t.workflows.toChoose, [
    ...(quantity ? [texts.counts[quantity](what, least === null ? "…" : number(least))] : []),
    ...(field
      ? [texts.totalIs(labels ? named(labels) : field, ...boundText({ is, value: value ?? 0 }))]
      : []),
  ]);
}

export const startText = (known: Known, { event, change, guard }: Pick<DraftStart, "event" | "change" | "guard">) =>
  withGuard(known, happening(known, event, change), guard);

export function wayText(known: Known, way: Omit<DraftWay, "id">): string {
  const { by, button, event, change, guard, records } = way;
  const expected = records && recordsExpected(known, records);
  if (by === "records") {
    return withGuard(known, t.workflows.records.ready(expected ?? t.workflows.toChoose), guard);
  }
  const what =
    by === "button"
      ? t.workflows.clicking(named(button) || t.workflows.unnamed)
      : happening(known, event, change);
  const whole = withGuard(known, what, guard);
  return expected ? t.workflows.records.waiting(whole, expected) : whole;
}

/** « 5 comptes ». Without the object, only the number. */
export const recordsText = (count: number, table: StructureTable | undefined) =>
  table ? countOf(count, table) : String(count);

/** Under the name of their object when there are several. `chosen`: kept even if it is gone. */
export function eventChoices(events: WorkflowEvent[], chosen: string) {
  const several = new Set(events.map(({ of }) => of)).size > 1;
  const choices = events.map(({ name, object, labels }) => ({
    value: name,
    label: several ? named(labels) : t.workflows.eventOf(named(object), named(labels)),
    ...(several && { group: named(object) }),
  }));
  const known = !chosen || choices.some(({ value }) => value === chosen);
  return known ? choices : [...choices, { value: chosen, label: chosen }];
}
