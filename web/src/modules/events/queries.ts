import { useQuery } from "@tanstack/react-query";
import type { Action } from "../../api/types/Action.ts";
import type { ApplicationEvents } from "../../api/types/ApplicationEvents.ts";
import type { DateDeed } from "../../api/types/DateDeed.ts";
import type { EventDeed } from "../../api/types/EventDeed.ts";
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

/** What can be done with each event that the company makes. */
export function useEventActions() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "schemas", "event actions"],
    queryFn: () => api<Action<EventDeed>[]>("GET", `${EVENTS_API}/actions`),
    // Someone else may have started to change the settings.
    staleTime: 0,
  });
}

/** What can be done with each date that has one leave. */
export function useDateActions() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "schemas", "dates", "actions"],
    queryFn: () => api<Action<DateDeed>[]>("GET", "/agenda/rules/actions"),
    staleTime: 0,
  });
}
