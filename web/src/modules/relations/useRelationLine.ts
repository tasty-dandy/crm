import type { Event } from "../../api/types/Event.ts";
import { ownName } from "../../i18n/names.ts";
import { useObjects, useRelationTypes } from "./queries.ts";
import { relationLine } from "./told.ts";

/** How the history of a record tells one of its relations. Nothing for what is told elsewhere. */
export function useRelationLine(here: string, events: Event[] | undefined) {
  // Most histories have none.
  const some = events?.some(({ kind }) => kind.startsWith("relation.")) ?? false;
  const types = useRelationTypes(some).data?.types ?? [];
  const objects = useObjects();
  const objectOf = (object: string) => {
    const its = objects(object);
    return its && { target: its.target, name: ownName(its.names) };
  };
  return (event: Event) => relationLine(event, here, types, objectOf);
}
