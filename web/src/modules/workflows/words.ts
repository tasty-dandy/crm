/** What the screens say of a workflow, with the names of what it uses. */
import type { StructureTable } from "../../api/types/StructureTable.ts";
import type { WorkflowEvent } from "../../api/types/WorkflowEvent.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { countOf } from "../schemas/objects/model.ts";
import type { DraftStart, DraftWay } from "./draft.ts";

export interface Known {
  events: WorkflowEvent[];
  guards: { key: string; labels: WorkflowEvent["labels"] }[];
}

/** « Compte · Création ». Its key for someone who does not see it any more. */
export function eventText({ events }: Pick<Known, "events">, name: string): string {
  if (!name) return t.workflows.toChoose;
  const event = events.find((one) => one.name === name);
  return event ? t.workflows.eventOf(named(event.object), named(event.labels)) : name;
}

const withGuard = ({ guards }: Known, what: string, guard: string | null) => {
  if (guard === null) return what;
  const found = guards.find(({ key }) => key === guard);
  return t.workflows.ifMet(what, found ? named(found.labels) : guard);
};

export const startText = (known: Known, { event, guard }: Omit<DraftStart, "id">) =>
  withGuard(known, eventText(known, event), guard);

export const wayText = (known: Known, { by, button, event, guard }: DraftWay) =>
  withGuard(
    known,
    by === "button"
      ? t.workflows.clicking(named(button) || t.workflows.unnamed)
      : eventText(known, event),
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
