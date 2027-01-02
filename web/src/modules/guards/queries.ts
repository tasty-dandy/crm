import { keepPreviousData, useQuery, useQueryClient } from "@tanstack/react-query";
import type { Action } from "../../api/types/Action.ts";
import type { GuardCount } from "../../api/types/GuardCount.ts";
import type { GuardDeed } from "../../api/types/GuardDeed.ts";
import type { GuardDetail } from "../../api/types/GuardDetail.ts";
import type { GuardGroup } from "../../api/types/GuardGroup.ts";
import type { GuardOutcome } from "../../api/types/GuardOutcome.ts";
import type { GuardRecord } from "../../api/types/GuardRecord.ts";
import type { GuardRecordType } from "../../api/types/GuardRecordType.ts";
import { useMemo } from "react";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { useCountries } from "../../core/countries.ts";
import { WIDGETS } from "../records/queries.ts";
import { useLists } from "../schemas/queries.ts";

export function useGuards() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "guards"],
    queryFn: () => api<GuardDetail[]>("GET", "/guards"),
  });
}

/** What can be done with each of them. */
export function useGuardActions() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "guards", "actions"],
    queryFn: () => api<Action<GuardDeed>[]>("GET", "/guards/actions"),
    // Someone else may have started to change the settings.
    staleTime: 0,
  });
}

/** The types of record, with what conditions can be about, and their values. */
export function useKnown() {
  const { tenant, api } = useTenant();
  const lists = useLists();
  const countries = useCountries();
  // With the properties: it is read again when one changes.
  const types = useQuery({
    queryKey: [tenant.id, "schemas", "guards"],
    queryFn: () => api<GuardRecordType[]>("GET", "/guards/objects"),
  });
  const failed = [types, lists, countries].find(({ error }) => error);
  const data = useMemo(
    () =>
      types.data && lists.data && countries.data
        ? { types: types.data, lists: lists.data, countries: countries.data }
        : undefined,
    [types.data, lists.data, countries.data],
  );
  return { data, error: failed?.error ?? null, refetch: () => void failed?.refetch() };
}

/** Conditions that may not be saved yet. */
interface Asked {
  object: string;
  definition: GuardGroup;
}

const queryOf = ({ object, definition }: Asked, more: Record<string, string> = {}) =>
  new URLSearchParams({ object, definition: JSON.stringify(definition), ...more }).toString();

/** How many records meet some conditions. `null` while something is missing. */
export function useCount(asked: Asked | null) {
  const { tenant, api } = useTenant();
  const query = asked && queryOf(asked);
  return useQuery({
    // Read again with the records: other pages change them.
    queryKey: [tenant.id, "guards", "count", query],
    queryFn: () => api<GuardCount>("GET", `/guards/count?${query}`),
    enabled: query !== null,
    placeholderData: keepPreviousData,
    staleTime: 0,
  });
}

/** How many records some conditions would leave out, among those that a guard lets in now. */
export function useLeaving(asked: { id: string; definition: GuardGroup } | null) {
  const { tenant, api } = useTenant();
  const query =
    asked && new URLSearchParams({ definition: JSON.stringify(asked.definition) }).toString();
  return useQuery({
    queryKey: [tenant.id, "guards", "leaving", asked?.id, query],
    queryFn: () => api<number>("GET", `/guards/${asked!.id}/leaving?${query}`),
    enabled: asked !== null,
    staleTime: 0,
  });
}

/** Whether a record meets some conditions, one by one. */
export function useOutcome(asked: Asked | null, record: string | null) {
  const { tenant, api } = useTenant();
  const query = asked && record && queryOf(asked, { record });
  return useQuery({
    queryKey: [tenant.id, "guards", "try", query],
    queryFn: () => api<GuardOutcome>("GET", `/guards/try?${query}`),
    enabled: Boolean(query),
    staleTime: 0,
  });
}

export function useFound(object: string, search: string) {
  const { tenant, api } = useTenant();
  const query = new URLSearchParams({ object, search });
  return useQuery({
    queryKey: [tenant.id, "guards", "records", object, search],
    queryFn: () => api<GuardRecord[]>("GET", `/guards/records?${query}`),
    placeholderData: keepPreviousData,
  });
}

/** A change of the guards, after which they are read again. */
export function useGuardChange<Input, Output>(
  change: (input: Input) => Promise<Output>,
  { onSaved, onDone }: { onSaved: () => void; onDone: (output: Output) => void },
) {
  const { tenant } = useTenant();
  const queryClient = useQueryClient();
  // What the widgets show depends on them.
  const refresh = () =>
    Promise.all(
      ["guards", WIDGETS].map((name) =>
        queryClient.invalidateQueries({ queryKey: [tenant.id, name] }),
      ),
    );
  return useAction({
    mutationFn: change,
    onSuccess: () => {
      onSaved();
      return refresh();
    },
    // Someone else changed or used it: show how it is now.
    onError: () => void refresh(),
    onDone,
  });
}
