/**
 * The module that someone is in, for the pages that are of none: the guards and the presets of the
 * company. This tab remembers it, so that « Modules » stays where it was around them.
 */
import type { OwnModule } from "../../../api/types/OwnModule.ts";
import type { Structure } from "../../../api/types/Structure.ts";
import { objectsOf } from "./model.ts";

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
  if (last !== null && [...structure.blocks, ...modules].some(({ key }) => key === last)) {
    return last;
  }
  const objects = objectsOf(structure);
  return (objects.find(({ object }) => object === about) ?? objects[0]!).block;
}
