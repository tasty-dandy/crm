import { keepPreviousData, useQuery } from "@tanstack/react-query";
import type { RustChanges } from "../../../api/types/RustChanges.ts";
import type { RustNewest } from "../../../api/types/RustNewest.ts";
import type { RustOffer } from "../../../api/types/RustOffer.ts";
import type { RustServices } from "../../../api/types/RustServices.ts";
import type { RustServiceView } from "../../../api/types/RustServiceView.ts";
import { useTenant } from "../../../core/tenant.ts";

/** As those of the other services: whatever changes one has all of them read again. */
const KEY = "services";
export const RUST = "/services/rust";
export const rustAddress = (id: string) => `${RUST}/${id}`;

/** A package, in the registry that has it. */
export interface Package {
  /** Address of the registry. */
  registry: string;
  package: string;
}

/** Each time, a registry is asked. */
const ASKED = { retry: false, refetchOnWindowFocus: false, refetchOnReconnect: false } as const;

export function useRustServices(enabled = true) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "rust"],
    queryFn: () => api<RustServices>("GET", RUST),
    enabled,
  });
}

export function useRustService(id: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "rust", id],
    queryFn: () => api<RustServiceView>("GET", rustAddress(id)),
  });
}

/** The newest first. `null`: nothing is asked yet. */
export function useVersions(of: Package | null) {
  const { tenant, api } = useTenant();
  return useQuery({
    ...ASKED,
    queryKey: [tenant.id, KEY, "rust versions", of],
    queryFn: () => api<string[]>("GET", `${RUST}/versions?${new URLSearchParams({ ...of! })}`),
    enabled: of !== null,
  });
}

/** What a version holds. */
export function useContent(of: Package | null, version: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    ...ASKED,
    queryKey: [tenant.id, KEY, "rust content", of, version],
    queryFn: () => api<RustOffer[]>("GET", `${RUST}/content?${new URLSearchParams({ ...of!, version })}`),
    enabled: of !== null && version !== "",
  });
}

export function useNewest(id: string, enabled: boolean) {
  const { tenant, api } = useTenant();
  return useQuery({
    ...ASKED,
    queryKey: [tenant.id, KEY, "rust", id, "newest"],
    queryFn: () => api<RustNewest>("GET", `${rustAddress(id)}/newest`),
    enabled,
  });
}

/** What another version would change. */
export function useChanges(id: string, version: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    ...ASKED,
    queryKey: [tenant.id, KEY, "rust", id, "changes", version],
    queryFn: () => api<RustChanges>("GET", `${rustAddress(id)}/changes?${new URLSearchParams({ version })}`),
    placeholderData: keepPreviousData,
  });
}
