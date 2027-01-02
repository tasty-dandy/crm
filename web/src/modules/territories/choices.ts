import type { ZoneFile } from "../../api/types/ZoneFile.ts";
import type { ZoneFileInput } from "../../api/types/ZoneFileInput.ts";
import type { ZoneFileProperty } from "../../api/types/ZoneFileProperty.ts";
import type { ZonePropertyInput } from "../../api/types/ZonePropertyInput.ts";
import type { ZonePropertyRole } from "../../api/types/ZonePropertyRole.ts";

/** What a property of the file becomes. */
export type Use = ZonePropertyRole | "none";

export const inputOf = (file: ZoneFile): ZoneFileInput => ({
  name: file.name,
  source: file.source,
  notice: file.notice,
  columns: file.columns.map(({ source, name, kind, role }) => ({ source, name, kind, role })),
  smallest_wins: file.smallest_wins,
  winners: [],
});

/**
 * The properties once this one is used otherwise, in the order of the file. Only one can be the
 * identifier, and one the name: the previous one stays, as any other.
 */
export function usedAs(
  columns: ZonePropertyInput[],
  found: ZoneFileProperty[],
  source: string,
  use: Use,
): ZonePropertyInput[] {
  const others = columns
    .filter((one) => one.source !== source)
    .map((one) =>
      use !== "property" && one.role === use ? { ...one, role: "property" as const } : one,
    );
  if (use === "none") return others;
  const before = columns.find((one) => one.source === source);
  const kind = before?.kind ?? found.find((one) => one.source === source)!.kind;
  // « 44000 » is not a number of anything.
  const one = { source, name: before?.name ?? source, kind: use === "property" ? kind : "text", role: use } as const;
  const all = new Map([...others, one].map((column) => [column.source, column]));
  return found.flatMap((property) => all.get(property.source) ?? []);
}
