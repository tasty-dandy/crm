/** What the screens say of a workflow, with the names of what it uses. */
import type { StructureTable } from "../../api/types/StructureTable.ts";
import type { WorkflowEvent } from "../../api/types/WorkflowEvent.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { countOf } from "../schemas/objects/model.ts";
import type { Known as Values } from "../guards/definition.ts";
import { changeText, type DraftChange } from "./change.ts";
import type { DraftStart, DraftWay } from "./draft.ts";

export interface Known {
  events: WorkflowEvent[];
  guards: { key: string; labels: WorkflowEvent["labels"] }[];
  /** What the records have, for the changes of them. */
  values: Values;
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

const withGuard = ({ guards }: Known, what: string, guard: string | null) => {
  if (guard === null) return what;
  const found = guards.find(({ key }) => key === guard);
  return t.workflows.ifMet(what, found ? named(found.labels) : guard);
};

export const startText = (known: Known, { event, change, guard }: Omit<DraftStart, "id">) =>
  withGuard(known, happening(known, event, change), guard);

export const wayText = (known: Known, { by, button, event, change, guard }: DraftWay) =>
  withGuard(
    known,
    by === "button"
      ? t.workflows.clicking(named(button) || t.workflows.unnamed)
      : happening(known, event, change),
    guard,
  );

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
