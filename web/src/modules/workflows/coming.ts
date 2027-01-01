/** What the steps of the workflows do by themselves, in the list of what will leave so. */
import type { WorkflowComing } from "../../api/types/WorkflowComing.ts";
import type { Foreseen } from "../../core/module.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { toldAction } from "./actions.ts";

export const stepComing: Foreseen = {
  events: () => ({
    "workflow_instance.expiring": t.coming.expiration.any,
    "workflow_instance.acting": t.coming.timed.any,
  }),
  tell: ({ labels, module, setting_id, details }) => {
    const why = details as WorkflowComing;
    const { step, after } = why;
    const texts = t.coming;
    const amount = after.amount ?? 0;
    const place = texts.inWorkflow(named(module?.labels ?? {}), named(labels));
    const what =
      why.kind === "expiration"
        ? {
            title: texts.expiration.title(named(labels)),
            launches: [texts.expiration.goesTo(named(why.to))],
          }
        : {
            title: texts.timed.title(named(labels)),
            onlyIf: why.guard ? texts.guard(named(why.guard)) : t.dates.noGuard,
            launches: [toldAction(why.action)],
          };
    return {
      ...what,
      source: texts.expiration.source(named(step)),
      delay: texts.expiration.delay(amount, after.unit),
      because: texts.expiration.because(amount, after.unit, named(step)),
      setIn: setting_id ? place : texts.deleted(place),
    };
  },
};
