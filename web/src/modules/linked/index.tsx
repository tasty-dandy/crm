import { useMemo } from "react";
import type { LinkedTable } from "../../api/types/LinkedTable.ts";
import type { ScreenModule, SuppliedProps } from "../../core/module.ts";
import { useLinkedTables } from "../schemas/queries.ts";
import { LinkedRows } from "./LinkedRows.tsx";
import { SpecializationCard } from "./SpecializationCard.tsx";

const NONE: LinkedTable[] = [];

/** The tables that the tenant linked to objects: each is a section of the page of a record. */
export const linked: ScreenModule = {
  // They have neither a page nor a list.
  menu: () => [],
  routes: [],
  useTenantPart: () => {
    const { data = NONE } = useLinkedTables();
    return useMemo(
      () => ({
        supplied: Object.fromEntries(
          // What only some rows have is shown with them.
          data.filter(({ host }) => host === null).map((table) => [
            `linked.${table.table}`,
            (props: SuppliedProps) =>
              table.kind === "specialization" ? (
                <SpecializationCard table={table} {...props} />
              ) : (
                <LinkedRows table={table} {...props} />
              ),
          ]),
        ),
      }),
      [data],
    );
  },
};
