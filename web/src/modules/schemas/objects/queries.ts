import { useQuery, useQueryClient } from "@tanstack/react-query";
import type { RecordType } from "../../../api/types/RecordType.ts";
import type { Structure } from "../../../api/types/Structure.ts";
import { useAction } from "../../../api/useAction.ts";
import { useTenant } from "../../../core/tenant.ts";
import { listKey } from "../typeLists.ts";

/** A value of a list, whether or not they can be a part of one another. */
export type ListValue = RecordType & { parent_id: string | null };

/** How the data of the CRM is arranged. Only changes with the program. */
export function useStructure() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "structure"],
    queryFn: () => api<Structure>("GET", "/structure"),
    staleTime: Infinity,
  });
}

/** How many records have each added field, by id. `null`: they cannot be read. */
export function useFieldCounts(target: string | null, readable: boolean) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "schemas", "counts", target],
    queryFn: () => api<Record<string, number>>("GET", `/schemas/tables/${target}/counts`),
    enabled: target !== null && readable,
  });
}

/** The values of a list, archived ones included. Those of a same parent are in order. */
export function useValues(url: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: listKey(tenant.id, url),
    queryFn: () => api<(RecordType & { parent_id?: string | null })[]>("GET", url),
    select: withParents,
  });
}

const withParents = (values: (RecordType & { parent_id?: string | null })[]): ListValue[] =>
  values.map((value) => ({ ...value, parent_id: value.parent_id ?? null }));

/** How many times each value is chosen, by id. */
export function useValueUses(url: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [...listKey(tenant.id, url), "uses"],
    queryFn: () => api<Record<string, number>>("GET", `${url}/uses`),
  });
}

/** A change of a list, after which it is read again, even if refused. */
export function useValueChange<Input, Output>(
  url: string,
  change: (input: Input) => Promise<Output>,
  onDone?: (output: Output) => void,
) {
  const { tenant } = useTenant();
  const queryClient = useQueryClient();
  const refresh = () => queryClient.invalidateQueries({ queryKey: listKey(tenant.id, url) });
  return useAction({
    mutationFn: change,
    onSuccess: refresh,
    onDone,
    onError: () => void refresh(),
  });
}
