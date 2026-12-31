import type { LinkedTable } from "../../api/types/LinkedTable.ts";
import { type RecordKind, targetOf } from "../records/kind.ts";
import { useLinkedTables } from "../schemas/queries.ts";

const NONE: LinkedTable[] = [];

/** The tables that the tenant linked to a type of record, the oldest first. */
export function useTablesOf(kind: RecordKind<string>): LinkedTable[] {
  const { data = NONE } = useLinkedTables();
  return data.filter(({ object }) => object === targetOf(kind));
}
