import { keepPreviousData, useQuery, useQueryClient } from "@tanstack/react-query";
import type { GuardCount } from "../../api/types/GuardCount.ts";
import type { GuardDetail } from "../../api/types/GuardDetail.ts";
import type { GuardGroup } from "../../api/types/GuardGroup.ts";
import type { GuardOutcome } from "../../api/types/GuardOutcome.ts";
import type { GuardRecord } from "../../api/types/GuardRecord.ts";
import type { GuardRecordType } from "../../api/types/GuardRecordType.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { useLists } from "../schemas/queries.ts";

export function useGuards() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "guards"],
    queryFn: () => api<GuardDetail[]>("GET", "/guards"),
  });
}

/** The types of record, with what conditions can be about, and the lists of values. */
export function useKnown() {
  const { tenant, api } = useTenant();
  const lists = useLists();
  // With the properties: it is read again when one changes.
  const types = useQuery({
    queryKey: [tenant.id, "schemas", "guards"],
    queryFn: () => api<GuardRecordType[]>("GET", "/guards/objects"),
  });
  const failed = [types, lists].find(({ error }) => error);
  return {
    data: types.data && lists.data && { types: types.data, lists: lists.data },
    error: failed?.error ?? null,
    refetch: () => void failed?.refetch(),
  };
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

/** Whether a record meets some conditions, one by one. */
export function useOutcome(asked: Asked, record: string) {
  const { tenant, api } = useTenant();
  const query = queryOf(asked, { record });
  return useQuery({
    queryKey: [tenant.id, "guards", "try", query],
    queryFn: () => api<GuardOutcome>("GET", `/guards/try?${query}`),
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
  const refresh = () => queryClient.invalidateQueries({ queryKey: [tenant.id, "guards"] });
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
