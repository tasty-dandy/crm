/** How the history of a record tells who had a masked value, and what waited for someone. */
import type { Event } from "../../api/types/Event.ts";
import type { Labels } from "../../api/types/Labels.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { type Line, rowOf } from "../records/changes.ts";

interface Row {
  labels: Labels;
  /** The one that it was given to, if it was not a person. */
  service: Labels | null;
}

interface ChangeRow {
  labels: Labels;
  reason: string | null;
  alone: boolean;
}

/** Nothing for an event that is about something else. */
export function shownLine(event: Event): Line | null {
  if (event.kind !== "shown_value.created") return null;
  const row = rowOf<Row>(event, "schemas.shown_values").after;
  if (!row) return null;
  const field = named(row.labels);
  const { shown, given } = t.schemas.masked;
  const verb = row.service ? given(field, named(row.service)) : shown(field);
  return { icon: "lock", color: "orange", verb, details: [] };
}

/** What became of a change that waits for someone else. */
export function changeLine(event: Event): Line | null {
  const [object, what] = event.kind.split(".");
  if (object !== "change_request") return null;
  const row = rowOf<ChangeRow>(event, "schemas.change_requests").after;
  const { alone, ...verbs } = t.schemas.approvals.history;
  if (!row || !what || !(what in verbs)) return null;
  const done = what === "accepted" || what === "created";
  return {
    icon: done ? "check" : "lock",
    color: what === "accepted" ? "green" : "orange",
    verb: verbs[what as keyof typeof verbs](named(row.labels)),
    details: [
      ...(what === "refused" && row.reason ? [row.reason] : []),
      ...(what === "accepted" && row.alone ? [alone] : []),
    ],
  };
}
