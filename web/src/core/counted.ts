import { useContext } from "react";
import type { Assigned } from "../api/types/Assigned.ts";
import { t } from "../i18n/index.ts";
import { list } from "../ui/format.ts";
import { Modules } from "./module.ts";

/** « 2 comptes et 1 contact », in the words of the modules that have them. */
export function useCounted(): (records: Assigned[]) => string {
  const modules = useContext(Modules);
  return (records) => {
    const sums = new Map<string, number>();
    for (const { object, count } of records) sums.set(object, (sums.get(object) ?? 0) + count);
    return list(
      [...sums].map(([object, count]) => {
        const module = modules.find(({ successor }) => successor?.[object]);
        return (module?.successor?.[object] ?? t.members.handover.records)(count);
      }),
    );
  };
}
