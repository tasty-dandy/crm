import { useQuery, useQueryClient } from "@tanstack/react-query";
import type { FillProposal } from "../../api/types/FillProposal.ts";
import type { FillView } from "../../api/types/FillView.ts";
import type { Service } from "../../api/types/Service.ts";
import type { ServiceOffer } from "../../api/types/ServiceOffer.ts";
import type { ServiceView } from "../../api/types/ServiceView.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";

const KEY = "services";
export const SERVICES = "/services";
export const serviceAddress = (id: string) => `${SERVICES}/${id}`;
export const fillAddress = (target: string) => `${SERVICES}/fills/${encodeURIComponent(target)}`;

/** Full name of a service, as what uses it has it. */
export const fullName = ({ module, key }: Pick<Service, "module" | "key">) => `m_${module}:${key}`;

/** Every service that something of this module can call, and who proposes it. */
export function useOffers(module: string, enabled: boolean) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "offers", module],
    queryFn: () =>
      api<ServiceOffer[]>("GET", `${SERVICES}/offers?${new URLSearchParams({ module })}`),
    enabled,
  });
}

/** Those of all the modules, for whoever sets them. */
export function useServices(enabled = true) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY],
    queryFn: () => api<Service[]>("GET", SERVICES),
    enabled,
  });
}

export function useService(id: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "one", id],
    queryFn: () => api<ServiceView>("GET", serviceAddress(id)),
  });
}

/** The tables that services fill in: everyone who adds a row needs them. */
export function useFills() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "fills"],
    queryFn: () => api<FillView[]>("GET", `${SERVICES}/fills`),
  });
}

/** What the service of a table finds. `null`: not enough is typed. */
export function useFound(target: string, text: string | null) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "found", target, text],
    queryFn: () => api<FillProposal[]>("POST", `${fillAddress(target)}/search`, { text }),
    enabled: text !== null,
    // Each time is a call to an outside site.
    retry: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    staleTime: Infinity,
    gcTime: 60_000,
  });
}

/** A change of the services, after which all that shows them is read again. */
export function useServiceChange<Input, Output = unknown>(
  change: (api: ReturnType<typeof useTenant>["api"], input: Input) => Promise<Output>,
  { onSaved, onDone }: { onSaved?: () => void; onDone?: (output: Output) => void } = {},
) {
  const { tenant, api } = useTenant();
  const queryClient = useQueryClient();
  return useAction<Output, Input>({
    mutationFn: (input) => change(api, input),
    onSuccess: () => {
      onSaved?.();
      queryClient.removeQueries({ queryKey: [tenant.id, KEY], type: "inactive" });
      return queryClient.invalidateQueries({ queryKey: [tenant.id, KEY] });
    },
    ...(onDone && { onDone }),
  });
}
