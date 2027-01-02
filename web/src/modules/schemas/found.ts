/** What a link can lead to, as the server finds it. */
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import type { Field } from "../../api/types/Field.ts";
import type { LinkedRecord } from "../../api/types/LinkedRecord.ts";
import { useTenant } from "../../core/tenant.ts";
import { LINKS } from "./queries.ts";

/** At most what the server sends. */
export const SHOWN = 10;

export function useFound(field: Field, search: string, enabled: boolean) {
  const { tenant, api } = useTenant();
  const target = field.target!;
  // Its guard for the search or its team, if it has one, is up to the server.
  const limited = Boolean(field.search_guard || field.among_team) && field.id;
  const query = new URLSearchParams({ search, ...(limited && { field: limited }) });
  return useQuery({
    queryKey: [tenant.id, LINKS, target, search, limited],
    queryFn: () => api<LinkedRecord[]>("GET", `/schemas/links/${target}?${query}`),
    placeholderData: keepPreviousData,
    enabled,
  });
}
