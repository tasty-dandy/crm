import { useQuery, useQueryClient } from "@tanstack/react-query";
import type { WebhookContractView } from "../../api/types/WebhookContractView.ts";
import type { Webhooks } from "../../api/types/Webhooks.ts";
import type { WebhookServiceView } from "../../api/types/WebhookServiceView.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";

const KEY = "webhooks";
/** Of a contract, with all its files. The server says it too. */
export const MAX_SIZE = 1024 * 1024;

export const PAGE = "reglages/services-webhook";
export const servicePage = (id: string) => `${PAGE}/${id}`;

/** The services, and the files of « Contrats entrants ». */
export function useWebhooks() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY],
    queryFn: () => api<Webhooks>("GET", "/webhooks"),
  });
}

export function useWebhookService(id: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "service", id],
    queryFn: () => api<WebhookServiceView>("GET", `/webhooks/services/${id}`),
    // Gone: trying again would only make someone wait.
    retry: false,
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
