import type { Structure } from "../../api/types/Structure.ts";

/** Key of the block that an object is a part of: its widgets are shown there. */
export const blockOf = ({ tables, blocks }: Structure, object: string): string | undefined =>
  tables.find((table) => table.kind === "object" && table.object === object)?.block ??
  // The base one, for what belongs to no block that can be seen.
  blocks[0]?.key;
