/** How the history of a record tells that someone, or a service, had a whole masked value. */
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
