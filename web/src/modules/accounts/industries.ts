import { useQuery, useQueryClient } from "@tanstack/react-query";
import type { Industry } from "../../api/types/Industry.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { pathName } from "./industryTree.ts";

export const INDUSTRIES = "/accounts/industries";
const keyOf = (tenant: string) => [tenant, "accounts", "industries"];

/** All of them, archived ones included. Those of a same parent are in order. */
export function useIndustries() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: keyOf(tenant.id),
    queryFn: () => api<Industry[]>("GET", INDUSTRIES),
  });
}

/** A change of the tree, after which it is read again, even if refused. */
export function useIndustryChange<Input>(
  change: (input: Input) => Promise<unknown>,
  onDone?: () => void,
) {
  const { tenant } = useTenant();
  const queryClient = useQueryClient();
  const refresh = () => queryClient.invalidateQueries({ queryKey: keyOf(tenant.id) });
  return useAction({
    mutationFn: change,
    onSuccess: async () => {
      await refresh();
      onDone?.();
    },
    onError: () => void refresh(),
  });
}

/** Names of the industries, by id: alone, or with those they are a part of. */
export function useIndustryNames() {
  const { data } = useIndustries();
  const nameWith = (text: (all: Industry[], id: string) => string) => (id: string) =>
    data ? text(data, id) || t.accounts.industries.deleted : "…";
  return {
    short: nameWith((all, id) => named(all.find((industry) => industry.id === id)?.labels ?? {})),
    full: nameWith(pathName),
  };
}
