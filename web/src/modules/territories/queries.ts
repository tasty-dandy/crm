import { keepPreviousData, useQuery, useQueryClient } from "@tanstack/react-query";
import type { ZoneFile } from "../../api/types/ZoneFile.ts";
import type { ZonePage } from "../../api/types/ZonePage.ts";
import type { ZoneSet } from "../../api/types/ZoneSet.ts";
import type { ZoneSetAction } from "../../api/types/ZoneSetAction.ts";
import type { ZoneSets } from "../../api/types/ZoneSets.ts";
import type { Action } from "../../api/types/Action.ts";
import { useTenant } from "../../core/tenant.ts";

export const ZONE_SETS = "/territories/zone-sets";
export const ZONE_FILES = "/territories/zone-files";

const KEY = "territories";
/** While cells are being worked out. */
const SOON = 1000;
/** Zones shown at once. */
export const ZONES_SHOWN = 50;

export function useZoneSets() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "sets"],
    queryFn: () => api<ZoneSets>("GET", ZONE_SETS),
    refetchInterval: ({ state }) =>
      state.data?.sets.some(({ computing }) => computing) ? 2 * SOON : false,
  });
}

export function useZoneSet(id: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "set", id],
    queryFn: () => api<ZoneSet>("GET", `${ZONE_SETS}/${id}`),
    refetchInterval: ({ state }) => (state.data?.computing ? SOON : false),
  });
}

export function useZones(id: string, search: string, page: number) {
  const { tenant, api } = useTenant();
  const query = new URLSearchParams({
    ...(search.trim() && { search: search.trim() }),
    limit: String(ZONES_SHOWN),
    offset: String(page * ZONES_SHOWN),
  });
  return useQuery({
    queryKey: [tenant.id, KEY, "set", id, "zones", query.toString()],
    queryFn: () => api<ZonePage>("GET", `${ZONE_SETS}/${id}/zones?${query}`),
    placeholderData: keepPreviousData,
  });
}

const fileKey = (tenant: string, id: string) => [tenant, KEY, "file", id];

export function useZoneFile(id: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: fileKey(tenant.id, id),
    queryFn: () => api<ZoneFile>("GET", `${ZONE_FILES}/${id}`),
    refetchInterval: ({ state }) => (state.data?.computing ? SOON : false),
  });
}

export function useKeepZoneFile() {
  const { tenant } = useTenant();
  const queryClient = useQueryClient();
  return (file: ZoneFile) => queryClient.setQueryData(fileKey(tenant.id, file.id), file);
}

/** Lists, guards and maps read them too. */
export function useRefreshZones() {
  const { tenant } = useTenant();
  const queryClient = useQueryClient();
  return () => queryClient.invalidateQueries({ queryKey: [tenant.id] });
}

/** Sends a file of contours: for a new set, or to give other zones to this one. */
export function useSendContours() {
  const { perform } = useTenant();
  return (action: Action<ZoneSetAction>, file: File, set?: string) => {
    const query = new URLSearchParams({ name: file.name, ...(set && { set }) });
    return perform<ZoneFile>(action, "POST", `${ZONE_FILES}?${query}`, file);
  };
}
