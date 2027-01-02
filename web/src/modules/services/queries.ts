import { keepPreviousData, useQuery, useQueryClient } from "@tanstack/react-query";
import type { Action } from "../../api/types/Action.ts";
import type { FillProposal } from "../../api/types/FillProposal.ts";
import type { FillView } from "../../api/types/FillView.ts";
import type { Service } from "../../api/types/Service.ts";
import type { ServiceAction } from "../../api/types/ServiceAction.ts";
import type { ServiceOffer } from "../../api/types/ServiceOffer.ts";
import type { Services } from "../../api/types/Services.ts";
import type { ServiceTrial } from "../../api/types/ServiceTrial.ts";
import type { ServiceView } from "../../api/types/ServiceView.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";

const KEY = "services";
export const SERVICES = "/services";
export const serviceAddress = (id: string) => `${SERVICES}/${id}`;
export const fillAddress = (target: string) => `${SERVICES}/fills/${encodeURIComponent(target)}`;

/** Full name of a service, as what uses it has it. */
export const fullName = ({ module, key }: Pick<Service, "module" | "key">) => `m_${module}:${key}`;

/** The same of one in Rust. */
export const rustName = ({ module, key }: Pick<Service, "module" | "key">) => `m_${module}.rust:${key}`;

/** What a module can call. `module`: `null` for what is ready in every one. */
export function useOffers(module: string | null, enabled: boolean) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "offers", module],
    queryFn: () =>
      api<ServiceOffer[]>("GET", `${SERVICES}/offers${module === null ? "" : `?${new URLSearchParams({ module })}`}`),
    enabled,
  });
}

/** Those of all the modules, and what can be done without any, for whoever sets them. */
export function useServiceList() {
  const { tenant, api } = useTenant();
  return useQuery({ queryKey: [tenant.id, KEY], queryFn: () => api<Services>("GET", SERVICES) });
}

/** Those of the CRM that can fill a table. */
export function useNativeFillers(enabled = true) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY],
    queryFn: () => api<Services>("GET", SERVICES),
    select: ({ native }) => native,
    enabled,
  });
}

/** Only the services. */
export function useServices(enabled = true) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY],
    queryFn: () => api<Services>("GET", SERVICES),
    select: ({ services }) => services,
    enabled,
  });
}

/**
 * What leaves of a service, and what is kept of an answer, while someone writes it: nobody is
 * called. `null`: nothing can be told yet.
 */
export function useTold(action: Action<ServiceAction>, address: string, asked: unknown) {
  const { tenant, perform } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "service-told", address, asked],
    queryFn: () => perform<ServiceTrial>(action, "POST", address, asked),
    enabled: asked !== null,
    placeholderData: keepPreviousData,
    // The record may have changed since.
    staleTime: 0,
    gcTime: 0,
    retry: false,
    refetchOnWindowFocus: false,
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
  change: (calls: ReturnType<typeof useTenant>, input: Input) => Promise<Output>,
  { onSaved, onDone }: { onSaved?: () => void; onDone?: (output: Output) => void } = {},
) {
  const calls = useTenant();
  const { tenant } = calls;
  const queryClient = useQueryClient();
  return useAction<Output, Input>({
    mutationFn: (input) => change(calls, input),
    onSuccess: () => {
      onSaved?.();
      queryClient.removeQueries({ queryKey: [tenant.id, KEY], type: "inactive" });
      return queryClient.invalidateQueries({ queryKey: [tenant.id, KEY] });
    },
    ...(onDone && { onDone }),
  });
}
