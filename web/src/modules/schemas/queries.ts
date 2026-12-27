import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useTenant } from "../../core/tenant.ts";
import type { ExtendableTable } from "../../api/types/ExtendableTable.ts";
import type { SchemaDetail } from "../../api/types/SchemaDetail.ts";
import { useAction } from "../../api/useAction.ts";

/** Every schema of the tenant, archived ones included: old values use them. */
export function useSchemas() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "schemas"],
    queryFn: async () => {
      const [active, archived] = await Promise.all([
        api<SchemaDetail[]>("GET", "/schemas"),
        api<SchemaDetail[]>("GET", "/schemas?archived=true"),
      ]);
      return [...active, ...archived];
    },
  });
}

/** The tables that can be given properties. */
export function useTables() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "tables"],
    queryFn: () => api<ExtendableTable[]>("GET", "/schemas/tables"),
    staleTime: Infinity,
  });
}

/** Ids of the properties filled in at least one record. */
export function useUsedFields() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "schemas", "used"],
    queryFn: () => api<string[]>("GET", "/schemas/used"),
  });
}

/** Address of the fields of a group, relative to the tenant. */
export const groupPath = (fieldId: string) => `proprietes/groupes/${fieldId}`;

/** A change of the schemas, after which they are read again. */
export function useSchemaChange<Input, Output>(
  change: (input: Input) => Promise<Output>,
  onDone?: (output: Output) => void,
) {
  const { tenant } = useTenant();
  const queryClient = useQueryClient();
  return useAction({
    mutationFn: change,
    onSuccess: async (output) => {
      await queryClient.invalidateQueries({ queryKey: [tenant.id, "schemas"] });
      onDone?.(output);
    },
    // Someone else changed them: show what they are now.
    onError: () => void queryClient.invalidateQueries({ queryKey: [tenant.id, "schemas"] }),
  });
}
