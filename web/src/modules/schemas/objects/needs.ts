/** What the modules of the tenant need: the server checks the same. */
import type { Labels } from "../../../api/types/Labels.ts";

export interface Needing {
  key: string;
  labels: Labels;
  needs: string[];
}

/** Those that need this one. */
export const neededBy = <Module extends Needing>(modules: Module[], key: string) =>
  modules.filter(({ needs }) => needs.includes(key));

/** The program itself, for the modules of the tenants. */
const BASE = "base";

/** The modules within the reach of one: those that it needs, then itself. */
export const reachOf = (modules: Needing[], module: string) => [
  ...(modules.find(({ key }) => key === module)?.needs ?? []),
  module,
];

/** The lists that the fields of a module can have: its own, and those of the modules that it needs. */
export function listsFor<List extends { module: string | null }>(
  lists: List[],
  modules: Needing[],
  module: string,
): List[] {
  const reach = reachOf(modules, module);
  return lists.filter((list) => reach.includes(list.module ?? BASE));
}
