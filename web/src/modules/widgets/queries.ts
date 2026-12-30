import { useQuery } from "@tanstack/react-query";
import type { ScreenPage } from "../../api/types/ScreenPage.ts";
import type { WidgetData } from "../../api/types/WidgetData.ts";
import { useTenant } from "../../core/tenant.ts";
import { WIDGETS } from "../records/queries.ts";

/** A screen, and the record that it shows if it shows one. */
export interface Shown {
  screen: string;
  record: string | null;
}

const queryOf = (record: string | null, more: Record<string, string> = {}) =>
  new URLSearchParams({ ...(record === null ? {} : { record }), ...more }).toString();

/** What is on a screen, for this person and this record. `past`: as it was at some time. */
export function useScreenPage({ screen, record }: Shown, past: boolean) {
  const { tenant, api } = useTenant();
  const query = queryOf(record, past ? { past: "true" } : {});
  return useQuery({
    queryKey: [tenant.id, WIDGETS, screen, "page", query],
    queryFn: () => api<ScreenPage>("GET", `/widgets/screens/${screen}/page?${query}`),
  });
}

/** What one of its widgets shows. */
export function useWidgetData({ screen, record }: Shown, key: string) {
  const { tenant, api } = useTenant();
  const query = queryOf(record);
  return useQuery({
    queryKey: [tenant.id, WIDGETS, screen, "data", key, query],
    queryFn: () => api<WidgetData>("GET", `/widgets/screens/${screen}/data/${key}?${query}`),
  });
}
