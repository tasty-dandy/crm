import { useQuery, useQueryClient } from "@tanstack/react-query";
import type { ReceiverView } from "../../api/types/ReceiverView.ts";
import type { WebhookContractView } from "../../api/types/WebhookContractView.ts";
import type { WebhookExposed } from "../../api/types/WebhookExposed.ts";
import type { Webhooks } from "../../api/types/Webhooks.ts";
import type { WebhookServiceView } from "../../api/types/WebhookServiceView.ts";
import type { WebhookWaiting } from "../../api/types/WebhookWaiting.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { KEY as TRANSACTIONS_KEY } from "../transactions/queries.ts";

const KEY = "webhooks";
/** Of a contract, with all its files. The server says it too. */
export const MAX_SIZE = 1024 * 1024;

/** The right to change what the modules do. */
export const CREATE_MODULES = "schemas.create_modules";
export const PAGE = "reglages/services-webhook";
export const servicePage = (id: string) => `${PAGE}/${id}`;
/** In the address: which version of the contract is on the screen. */
export const VERSION = "version";
export const versionPage = (id: string, version: string) =>
  `${servicePage(id)}?${new URLSearchParams({ [VERSION]: version })}`;

/** The services, and the files of « Contrats entrants ». */
export function useWebhooks() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY],
    queryFn: () => api<Webhooks>("GET", "/webhooks"),
  });
}

/** `version`: of its contract. `null`: the newest one. */
export function useWebhookService(id: string, version: string | null) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "service", id, version],
    queryFn: () => {
      const asked = version === null ? "" : `?${new URLSearchParams({ version })}`;
      return api<WebhookServiceView>("GET", `/webhooks/services/${id}${asked}`);
    },
    // Gone: trying again would only make someone wait.
    retry: false,
  });
}

/** The address of a service in this environment, and what came there that was refused. */
export function useReceiver(id: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "receiver", id],
    queryFn: () => api<ReceiverView>("GET", `/webhooks/services/${id}/receiver`),
    // Messages come while nobody does anything here.
    refetchOnMount: "always",
  });
}

/** The exposed methods of each service, with what their messages hold, for who makes modules. */
export function useExposedMethods(enabled = true) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "exposed"],
    queryFn: () => api<WebhookExposed[]>("GET", "/webhooks/exposed"),
    enabled,
  });
}

/**
 * A version is added, filled or taken away: the transactions follow. What was read of the service is
 * only known to be old: the page may ask for what is gone.
 */
export function useVersionChange<Input = void, Output = unknown>(
  change: (input: Input) => Promise<Output>,
  onDone: (output: Output) => void,
) {
  const { tenant } = useTenant();
  const client = useQueryClient();
  return useAction<Output, Input>({
    mutationFn: change,
    onSuccess: () => {
      client.removeQueries({ queryKey: [tenant.id, KEY, "service"], type: "inactive" });
      return client.invalidateQueries({ queryKey: [tenant.id, TRANSACTIONS_KEY] });
    },
    onDone,
  });
}

/** The services that lack the transactions of the one that they were copied from. */
export function useWaiting() {
  const { tenant, api, can } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "waiting"],
    queryFn: () => api<WebhookWaiting[]>("GET", "/webhooks/waiting"),
    enabled: can(CREATE_MODULES),
  });
}

/** What another service has is copied: the transactions follow, and the fields that they need. */
export function useServiceCopy<Input, Output>(
  copy: (input: Input) => Promise<Output>,
  { onSaved, onDone }: { onSaved?: () => void; onDone?: (output: Output) => void },
) {
  const { tenant } = useTenant();
  const client = useQueryClient();
  return useAction<Output, Input>({
    mutationFn: copy,
    onSuccess: () => {
      onSaved?.();
      return client.invalidateQueries({ queryKey: [tenant.id] });
    },
    ...(onDone && { onDone }),
  });
}

export function useRefreshWebhooks() {
  const { tenant } = useTenant();
  const client = useQueryClient();
  return () => client.invalidateQueries({ queryKey: [tenant.id, KEY] });
}

/** Puts a file in « Contrats entrants », at once. */
export function useDeposit(onDone?: (view: WebhookContractView) => void) {
  const { api } = useTenant();
  const refresh = useRefreshWebhooks();
  return useAction({
    mutationFn: (input: { name: string; text: string }) =>
      api<WebhookContractView>("POST", "/webhooks/contracts", input),
    onSuccess: refresh,
    ...(onDone && { onDone }),
  });
}
