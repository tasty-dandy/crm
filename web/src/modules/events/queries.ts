import { useQuery } from "@tanstack/react-query";
import type { ApplicationEvents } from "../../api/types/ApplicationEvents.ts";
import { useTenant } from "../../core/tenant.ts";

export const EVENTS_API = "/schemas/events";

/** All that can happen in the application: what the company made, then what the CRM tells. */
export function useApplicationEvents(enabled = true) {
  const { tenant, api } = useTenant();
  return useQuery({
    // With the fields: it is read again when one changes.
    queryKey: [tenant.id, "schemas", "events"],
    queryFn: () => api<ApplicationEvents>("GET", EVENTS_API),
    enabled,
    // What uses them is set elsewhere.
    refetchOnMount: "always",
  });
}
