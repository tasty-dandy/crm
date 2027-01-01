import { useQuery, useQueryClient } from "@tanstack/react-query";
import type { TransactionShown } from "../../api/types/TransactionShown.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";

const KEY = "transactions";
export const TRANSACTIONS = "/transactions";

/** Those of all the modules. */
export function useTransactions() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY],
    queryFn: () => api<TransactionShown[]>("GET", TRANSACTIONS),
  });
}

/** A change of the transactions, after which all that shows them is read again. */
export function useTransactionChange<Input, Output = unknown>(
  change: (api: ReturnType<typeof useTenant>["api"], input: Input) => Promise<Output>,
  { onSaved, onDone }: { onSaved?: () => void; onDone?: (output: Output) => void } = {},
) {
  const { tenant, api } = useTenant();
  const client = useQueryClient();
  return useAction<Output, Input>({
    mutationFn: (input) => change(api, input),
    onSuccess: () => {
      onSaved?.();
      return client.invalidateQueries({ queryKey: [tenant.id, KEY] });
    },
    ...(onDone && { onDone }),
  });
}
