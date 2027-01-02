/** The events that the actions of a workflow send. */
import type { BusinessEvent } from "../../api/types/BusinessEvent.ts";
import type { Labels } from "../../api/types/Labels.ts";
import type { WorkflowDetail } from "../../api/types/WorkflowDetail.ts";
import type { WorkflowDefinition } from "../../api/types/WorkflowDefinition.ts";
import type { WorkflowEvent } from "../../api/types/WorkflowEvent.ts";
import { hearersOf } from "../buttons/effect.ts";
import { SEND } from "./actions.ts";
import type { WorkflowDraft } from "./draft.ts";

/** An event of the company, as an action names it. */
export interface Sendable {
  /** `m_installation.event:installation_done`. */
  target: string;
  labels: Labels;
  /** Name of the module that has it. */
  module: Labels;
}

/** Those that can be sent from a record, among all that a workflow can hear. */
export const sendablesOf = (events: WorkflowEvent[]): Sendable[] =>
  events.flatMap(({ name, labels, module, object }) =>
    module === null
      ? []
      : [{ target: `m_${module}.${name.replace(".", ":")}`, labels, module: object }],
  );

type Heard = Pick<BusinessEvent, "key" | "heard_by">;
type Workflow = Pick<WorkflowDetail, "id" | "labels" | "definition">;

/** What is being changed: a workflow, or an automation, that has no steps. */
export interface Changed {
  object: "workflow" | "automation";
  /** Empty for a new one. */
  id: string;
  labels: Labels;
  definition: Pick<WorkflowDefinition, "starts" | "steps">;
}

/** What hears an event, as if what is being changed was saved. */
export function hearersWith(
  event: Heard,
  workflows: Workflow[],
  { object, id, labels, definition }: Changed,
): string[] {
  const name = `event.${event.key}`;
  const hears =
    definition.starts.some((start) => start.event === name) ||
    definition.steps.some(({ transitions }) => transitions.some((way) => way.event === name));
  const others = event.heard_by.filter((one) => one.id !== id);
  const heard_by = hears ? [...others, { object, id, labels }] : others;
  return hearersOf({ key: event.key, heard_by }, [
    ...workflows.filter((one) => one.id !== id),
    { id, definition },
  ]);
}

/** Whether one of the actions of a workflow sends this event. */
export const sendsIt = ({ steps }: Pick<WorkflowDraft, "steps">, name: string) =>
  steps.some(({ actions }) =>
    [...actions.enter, ...actions.exit].some(
      ({ service, context }) =>
        service === SEND && context["event"]?.endsWith(`.${name.replace(".", ":")}`),
    ),
  );
