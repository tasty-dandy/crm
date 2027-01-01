/** How the history of a record tells its relations. */
import type { Event } from "../../api/types/Event.ts";
import type { Labels } from "../../api/types/Labels.ts";
import type { RelationType } from "../../api/types/RelationType.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { type Line, rowOf } from "../records/changes.ts";

interface Row {
  type_id: string;
  source_object: string;
  source_id: string;
  target_object: string;
  target_id: string;
}

const LOOKS = {
  "relation.created": { icon: "plus", color: "blue" },
  "relation.updated": { icon: "pen", color: "purple" },
  "relation.deleted": { icon: "box", color: "orange" },
} as const;

/**
 * `here`: id of the record whose history it is. `objectOf`: an object by its name on the server,
 * as the screens show it. Nothing for an event that is about something else.
 */
export function relationLine(
  event: Event,
  here: string,
  types: Pick<RelationType, "id" | "labels" | "inverse">[],
  objectOf: (object: string) => { target: string; name: string } | undefined,
): Line | null {
  const look = LOOKS[event.kind as keyof typeof LOOKS];
  const { before, after } = rowOf<Row>(event, "relations.relations");
  const row = after ?? before;
  if (!look || !row) return null;
  const forward = row.source_id === here;
  const type = types.find(({ id }) => id === row.type_id);
  const labels: Labels | undefined = forward ? type?.labels : type?.inverse;
  const [object, id] = forward
    ? [row.target_object, row.target_id]
    : [row.source_object, row.source_id];
  const other = objectOf(object);
  const told = t.relations.did;
  const verb = { "relation.created": told.added, "relation.updated": told.changed, "relation.deleted": told.removed };
  return {
    ...look,
    verb: verb[event.kind as keyof typeof LOOKS](labels ? named(labels) : null),
    details: [],
    ...(other && { records: [{ target: other.target, id, object: other.name }] }),
  };
}
