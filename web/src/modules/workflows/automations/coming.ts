/** The waits of the automations, in the list of what will leave by itself. */
import type { AutomationComing } from "../../../api/types/AutomationComing.ts";
import type { Foreseen } from "../../../core/module.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";

/** « 4 jours après l'erreur de « Envoyer un SMS » ». */
function waitText({ amount, unit, since }: AutomationComing): string {
  const texts = t.coming.waits;
  return since
    ? texts[since.outcome](amount, unit, named(since.service))
    : texts.start(amount, unit);
}

export const waitComing: Foreseen = {
  events: () => ({ "automation_run.waiting": t.coming.anyAutomation }),
  tell: ({ labels, module, setting_id, details }) => {
    const wait = details as AutomationComing;
    const texts = t.coming;
    const place = texts.inAutomation(named(module?.labels ?? {}), named(labels));
    return {
      title: texts.goesOn(named(labels)),
      source: texts.service + t.common.colon + named(wait.service),
      delay: waitText(wait),
      because: texts.asksToWait(waitText(wait)),
      launches: [wait.next ? texts.next(named(wait.next)) : texts.ends],
      setIn: setting_id ? place : texts.deleted(place),
    };
  },
};
