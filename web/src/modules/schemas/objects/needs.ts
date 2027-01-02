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

/** The modules within the reach of one: those that it needs, then itself. */
export const reachOf = (modules: Needing[], module: string) => [
  ...(modules.find(({ key }) => key === module)?.needs ?? []),
  module,
];
