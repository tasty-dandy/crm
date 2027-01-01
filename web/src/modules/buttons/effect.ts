/** What hears the event of a button. */
import type { BusinessEvent } from "../../api/types/BusinessEvent.ts";
import type { WorkflowDefinition } from "../../api/types/WorkflowDefinition.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { enumeration } from "../../i18n/words.ts";

/** As a button names it: `m_installation.event:installation_requested`. */
export const targetOf = ({ module, key }: Pick<BusinessEvent, "module" | "key">) =>
  `m_${module}.event:${key}`;

interface Hearing {
  id: string;
  definition: Pick<WorkflowDefinition, "starts" | "steps">;
}

/** « Workflow « Installation » : démarrage, étape « Prévue » ». */
export function hearersOf(
  { key, heard_by }: Pick<BusinessEvent, "key" | "heard_by">,
  workflows: Hearing[],
): string[] {
  const name = `event.${key}`;
  return heard_by.map(({ object, id, labels }) => {
    if (object === "automation") return t.buttons.automation(named(labels));
    if (object !== "workflow") return named(labels);
    const definition = workflows.find((one) => one.id === id)?.definition;
    const places = [
      ...(definition?.starts.some(({ event }) => event === name) ? [t.buttons.starts] : []),
      ...(definition?.steps ?? [])
        .filter(({ transitions }) => transitions.some(({ event }) => event === name))
        .map((step) => t.buttons.atStep(named(step.labels))),
    ];
    const what = t.buttons.workflow(named(labels));
    return places.length > 0 ? what + t.common.colon + enumeration(places) : what;
  });
}
