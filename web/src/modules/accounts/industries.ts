import { useQuery } from "@tanstack/react-query";
import type { Industry } from "../../api/types/Industry.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { listKey } from "../schemas/typeLists.ts";
import { pathName } from "../schemas/valueTree.ts";

const INDUSTRIES = "/accounts/industries";

/** All of them, archived ones included. Those of a same parent are in order. */
export function useIndustries() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: listKey(tenant.id, INDUSTRIES),
    queryFn: () => api<Industry[]>("GET", INDUSTRIES),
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
