import { useQuery, useQueryClient } from "@tanstack/react-query";
import type { ExternalContracts } from "../../../api/types/ExternalContracts.ts";
import type { ExternalContractView } from "../../../api/types/ExternalContractView.ts";
import type { ExternalMethodView } from "../../../api/types/ExternalMethodView.ts";
import { useAction } from "../../../api/useAction.ts";
import { useTenant } from "../../../core/tenant.ts";

const KEY = "external-contracts";
export const CONTRACTS = "/services/contracts";
export const contractAddress = (id: string) => `${CONTRACTS}/${id}`;
/** Of a contract, with all its files. The server says it too. */
export const MAX_SIZE = 3 * 1024 * 1024;

/** Those of all the modules, for whoever sets them. */
export function useExternalContracts(enabled = true) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY],
    queryFn: () => api<ExternalContracts>("GET", CONTRACTS),
    enabled,
  });
}

/** `null`: none to read. */
export function useExternalContract(id: string | null) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "one", id],
    queryFn: () => api<ExternalContractView>("GET", contractAddress(id!)),
    enabled: id !== null,
  });
}

/** What a method asks for and answers. `version`: of the contract, that can be read again. */
export function useExternalMethod(id: string, key: string | null, version: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "method", id, key, version],
    queryFn: () =>
      api<ExternalMethodView>("GET", `${contractAddress(id)}/method?${new URLSearchParams({ key: key! })}`),
    enabled: key !== null,
  });
}

/** A change of the contracts, after which all that shows them is read again. */
export function useContractChange<Input, Output = unknown>(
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
