import type { EventObject } from "../api/types/EventObject.ts";
import type { Names } from "../api/types/Names.ts";

/** Without case nor accents. */
export const plain = (text: string) =>
  text.normalize("NFD").replace(/\p{M}/gu, "").trim().toLowerCase();

/** The objects that bear a name, whole, and the others with the events that do. */
export function searched(
  objects: EventObject[],
  search: string,
  nameOf: (names: Names) => string,
): EventObject[] {
  const bears = ({ name, names }: { name: string; names: Names }) =>
    name.includes(search) || plain(nameOf(names)).includes(search);
  return objects
    .map((object) => (bears(object) ? object : { ...object, events: object.events.filter(bears) }))
    .filter((object) => object.events.length > 0);
}
