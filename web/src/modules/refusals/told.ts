/** How the history of a record tells that someone went on in spite of a rule. */
import type { Event } from "../../api/types/Event.ts";
import type { Labels } from "../../api/types/Labels.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { type Line, rowOf } from "../records/changes.ts";

interface Row {
  labels: Labels;
  reason: string;
}

/** Nothing for an event that is about something else. */
export function overrideLine(event: Event): Line | null {
  if (event.kind !== "refusal_override.created") return null;
  const row = rowOf<Row>(event, "refusals.overrides").after;
  return (
    row && {
      icon: "lock",
      color: "orange",
      verb: t.refusals.overrode(named(row.labels)),
      details: [row.reason],
    }
  ) ?? null;
}
