/** The dates of the records, in the list of what will leave by itself. */
import type { DateRuleComing } from "../../api/types/DateRuleComing.ts";
import type { Foreseen } from "../../core/module.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { hearersOf } from "../buttons/effect.ts";
import { shortDay } from "./dateRules.ts";

export const dateComing: Foreseen = {
  tell: ({ event, labels, module, details }) => {
    const { day, field, amount, unit, side, guard, launches } = details as DateRuleComing;
    const texts = t.coming;
    return {
      title: named(labels),
      source: texts.date + t.common.colon + named(field),
      delay: t.dates.delay(amount, unit, side),
      because: texts.isOn(named(field), shortDay(day)),
      onlyIf: guard ? texts.guard(named(guard)) : t.dates.noGuard,
      launches: hearersOf({ key: event.replace("event.", ""), heard_by: launches }, []),
      setIn: texts.inEvent(named(module?.labels ?? {}), named(labels)),
    };
  },
};
