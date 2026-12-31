/**
 * The module that someone is in, for the pages that are of none: the guards and the presets of the
 * company, the list of all the events, and « Modules » in the main menu. This tab remembers it, so that « Modules » stays where it was around them.
 */
import type { OwnModule } from "../../../api/types/OwnModule.ts";
import type { Structure } from "../../../api/types/Structure.ts";
import { named, ownName } from "../../../i18n/names.ts";
import { objectsOf } from "./model.ts";
import { pathTo, pathToModule } from "./place.ts";

const keyOf = (tenant: string) => `crm.modules.last.${tenant}`;

export const rememberModule = (tenant: string, module: string) =>
  sessionStorage.setItem(keyOf(tenant), module);

/** The last one, if it is still there. `about`: a type of record, for whoever comes from nowhere. */
export function lastModule(
  tenant: string,
  { structure, modules }: { structure: Structure; modules: OwnModule[] },
  about?: string,
): string {
  const last = sessionStorage.getItem(keyOf(tenant));
  const objects = objectsOf(structure);
  // One of the program only opens on an object.
  const known = [...objects.map(({ block }) => block), ...modules.map(({ key }) => key)];
  if (last !== null && known.includes(last)) return last;
  return (objects.find(({ object }) => object === about) ?? objects[0]!).block;
}

/** Its name, and its address inside the tenant. */
export function placeOfModule(
  { structure, modules }: { structure: Structure; modules: OwnModule[] },
  module: string,
): { name: string; to: string } {
  const own = modules.find(({ key }) => key === module);
  if (own) return { name: named(own.labels), to: pathToModule(module) };
  const block = structure.blocks.find(({ key }) => key === module);
  const first = objectsOf(structure).find((object) => object.block === module);
  return { name: block ? ownName(block.names) : module, to: first ? pathTo(first.object) : "objets" };
}
