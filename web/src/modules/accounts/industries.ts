import { useQuery } from "@tanstack/react-query";
import type { ListValueDetail } from "../../api/types/ListValueDetail.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { listKey } from "../schemas/typeLists.ts";
import { isKeyWithdrawn, pathName } from "../schemas/valueTree.ts";

const INDUSTRIES = "/accounts/industries";

/** All of them, archived ones included. Those of a same parent are in order. */
export function useIndustries() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: listKey(tenant.id, INDUSTRIES),
    queryFn: () => api<ListValueDetail[]>("GET", INDUSTRIES),
  });
}

/** Whether an industry was withdrawn, by key. */
export function useWithdrawnIndustry(): (key: string) => boolean {
  const { data } = useIndustries();
  return (key) => data !== undefined && isKeyWithdrawn(data, key);
}

/** Names of the industries, by key: alone, or with those they are a part of. */
export function useIndustryNames() {
  const { data } = useIndustries();
  const nameWith = (text: (industry: ListValueDetail, all: ListValueDetail[]) => string) => (key: string) => {
    if (!data) return "…";
    const industry = data.find((industry) => industry.key === key);
    return industry ? text(industry, data) : t.accounts.industries.deleted;
  };
  return {
    short: nameWith(({ labels }) => named(labels)),
    full: nameWith(({ id }, all) => pathName(all, id)),
  };
}
