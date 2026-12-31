/** What the modules of the tenant need: the server checks the same. */
import type { Labels } from "../../../api/types/Labels.ts";

export interface Needing {
  key: string;
  labels: Labels;
  needs: string[];
}

/**
 * The modules that lead from one to another by what they need, both included, if any do.
 * The shortest way: it is the easiest to understand.
 */
export function wayBetween<Module extends Needing>(
  modules: Module[],
  from: string,
  to: string,
): Module[] | null {
  const seen = new Set<string>();
  let ways: Module[][] = modules.filter(({ key }) => key === from).map((module) => [module]);
  while (ways.length > 0) {
    const next: Module[][] = [];
    for (const way of ways) {
      const last = way.at(-1)!;
      if (last.key === to) return way;
      if (seen.has(last.key)) continue;
      seen.add(last.key);
      const needed = modules.filter(({ key }) => last.needs.includes(key));
      next.push(...needed.map((module) => [...way, module]));
    }
    ways = next;
  }
  return null;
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
