/** How the server lists the records of a type: what a program reads is the same. */
import { useQuery } from "@tanstack/react-query";
import type { ListingView } from "../../api/types/ListingView.ts";
import { useTenant } from "../../core/tenant.ts";
import type { RecordKind } from "./kind.ts";

/**
 * Its columns, its filters, its orders, and what is at the top of the page of a record.
 * `chosen`: its columns on a page, as the settings of this page have them. They change with
 * the properties, and are read again with these.
 */
export function useListing({ one }: Pick<RecordKind<string>, "one">, chosen?: string[]) {
  const { tenant, api } = useTenant();
  const columns = chosen && `?${new URLSearchParams({ columns: chosen.join(",") })}`;
  return useQuery({
    queryKey: [tenant.id, "schemas", "listing", one, chosen ?? null],
    queryFn: () => api<ListingView>("GET", `/views/${encodeURIComponent(one)}${columns ?? ""}`),
    placeholderData: (before) => before,
  });
}
