/** What the steps of the workflows do by themselves, in the list of what will leave so. */
import type { WorkflowComing } from "../../api/types/WorkflowComing.ts";
import type { Foreseen } from "../../core/module.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";

export const stepComing: Foreseen = {
  events: () => ({ "workflow_instance.expiring": t.coming.expiration.any }),
  tell: ({ labels, module, setting_id, details }) => {
    const { step, after, to } = details as WorkflowComing;
    const texts = t.coming;
    const amount = after.amount ?? 0;
    const place = texts.inWorkflow(named(module?.labels ?? {}), named(labels));
    return {
      title: texts.expiration.title(named(labels)),
      source: texts.expiration.source(named(step)),
      delay: texts.expiration.delay(amount, after.unit),
      because: texts.expiration.because(amount, after.unit, named(step)),
      launches: [texts.expiration.goesTo(named(to))],
      setIn: setting_id ? place : texts.deleted(place),
    };
  },
};
