/** The messages in error, and those that wait for them. */
import { useQuery, useQueryClient } from "@tanstack/react-query";
import type { BlockageSummary } from "../api/types/BlockageSummary.ts";
import { useTenant } from "./tenant.ts";

export const BLOCKAGES = "reglages/evenements/blocages";
/** Of a page, and of what is asked for again at once. The server says it too. */
export const MAX = 100;

/** Others can correct something, or messages come. */
export const LOOK_AGAIN = 30_000;

const KEY = "blockages";
export const useBlockageKey = () => [useTenant().tenant.id, KEY];

/** How many there are, and what they are about. */
export function useBlockageSummary() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [...useBlockageKey(), "summary"],
    queryFn: () => api<BlockageSummary>("GET", "/events/blockages/summary"),
    enabled: tenant.is_admin,
    // Messages come while nobody does anything here.
    refetchOnMount: "always",
    refetchInterval: LOOK_AGAIN,
  });
}

/** The number in the tab, once something is over. */
export function useRecount() {
  const client = useQueryClient();
  const key = useBlockageKey();
  return () => client.invalidateQueries({ queryKey: [...key, "summary"] });
}

/** What was shown may have changed, in the journal too. */
export function useRefreshBlockages() {
  const client = useQueryClient();
  const key = useBlockageKey();
  const { tenant } = useTenant();
  return () =>
    Promise.all([
      client.invalidateQueries({ queryKey: key }),
      client.invalidateQueries({ queryKey: [tenant.id, "events"] }),
    ]);
}
