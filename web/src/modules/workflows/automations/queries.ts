import { useQuery } from "@tanstack/react-query";
import type { Action } from "../../../api/types/Action.ts";
import type { Automation } from "../../../api/types/Automation.ts";
import type { AutomationDeed } from "../../../api/types/AutomationDeed.ts";
import type { ScreenAction } from "../../../api/types/ScreenAction.ts";
import type { ServiceOffer } from "../../../api/types/ServiceOffer.ts";
import { useTenant } from "../../../core/tenant.ts";
import type { RecordKind } from "../../records/kind.ts";
import { useRecordChange } from "../../records/queries.ts";
import { WORKFLOWS } from "../queries.ts";

export const AUTOMATIONS = `${WORKFLOWS}/module-automations`;
export const addressOf = ({ module, key }: Pick<Automation, "module" | "key">) =>
  `${AUTOMATIONS}/${module}/${key}`;

/** Where whoever reads an automation finds the services that it can call. */
export const servicesOf = (module: string) => `${WORKFLOWS}/automation-services/${module}`;

/** Those of all the modules. */
export function useAutomations() {
  const { tenant, api } = useTenant();
  return useQuery({
    // With the workflows: read again after each change.
    queryKey: [tenant.id, "workflows", "automations"],
    queryFn: () => api<Automation[]>("GET", AUTOMATIONS),
  });
}

/** What can be done with each of them. */
export function useAutomationActions() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "workflows", "automation actions"],
    queryFn: () => api<Action<AutomationDeed>[]>("GET", `${AUTOMATIONS}/actions`),
    // Someone else may have started to change the settings.
    staleTime: 0,
  });
}

export function useItsOffers(module: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    // With the services: read again when one changes.
    queryKey: [tenant.id, "services", "automation offers", module],
    queryFn: () => api<ServiceOffer[]>("GET", servicesOf(module)),
  });
}

/** Has an automation in progress on a record go no further. */
export function useStop(kind: RecordKind<string>, onDone: () => void) {
  const { perform } = useTenant();
  return useRecordChange(
    kind,
    ({ stop, run }: { stop: ScreenAction; run: string }) =>
      perform(stop, "POST", `${WORKFLOWS}/automation-runs/${run}/stop`),
    onDone,
  );
}
