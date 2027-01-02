import { keepPreviousData, useQuery } from "@tanstack/react-query";
import type { DataExposure } from "../../api/types/DataExposure.ts";
import type { ReportViewPreview } from "../../api/types/ReportViewPreview.ts";
import type { ReportViews } from "../../api/types/ReportViews.ts";
import type { Snowflake } from "../../api/types/Snowflake.ts";
import { useTenant } from "../../core/tenant.ts";

export const EXPOSURE = "/feed/exposure";

/** Only for an administrator. */
export function useExposure(enabled = true) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "feed", "exposure"],
    queryFn: () => api<DataExposure>("GET", EXPOSURE),
    enabled,
  });
}

/** Names of the keys that read who these records are: what they read is kept elsewhere. */
export function useCopies(object: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "feed", "copies", object],
    queryFn: () => api<string[]>("GET", `/feed/copies/${object}`),
    refetchOnMount: "always",
  });
}

export const VIEWS = "/feed/views";

/** The same. */
export function useViews(enabled = true) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "feed", "views"],
    queryFn: () => api<ReportViews>("GET", VIEWS),
    enabled,
  });
}

/** The first rows of a view that may not be published yet. */
export function usePreview(asked: { object: string; guard: string | null; columns: string[] }) {
  const { tenant, api } = useTenant();
  const query = new URLSearchParams({ object: asked.object, columns: asked.columns.join(",") });
  if (asked.guard) query.set("guard", asked.guard);
  return useQuery({
    queryKey: [tenant.id, "feed", "preview", query.toString()],
    queryFn: () => api<ReportViewPreview>("GET", `${VIEWS}/preview?${query}`),
    enabled: asked.columns.length > 0,
    placeholderData: keepPreviousData,
    staleTime: 0,
  });
}

export const SNOWFLAKE = "/feed/snowflake";

/** How it goes, for as long as the page is open. */
export function useSnowflake() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "feed", "snowflake"],
    queryFn: () => api<Snowflake>("GET", SNOWFLAKE),
    refetchInterval: ({ state }) => (state.data?.link?.sending ? 2_000 : 60_000),
  });
}
