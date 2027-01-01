import { keepPreviousData, useQuery } from "@tanstack/react-query";
import type { RefusalRuleForm } from "../../api/types/RefusalRuleForm.ts";
import type { RefusalRules } from "../../api/types/RefusalRules.ts";
import { useTenant } from "../../core/tenant.ts";
import type { Draft } from "./draft.ts";

export const RULES = "/refusals/rules";

/** All the rules, whatever the object. */
export function useRefusalRules() {
  const { tenant, api } = useTenant();
  const { permissions, culture, cultures, settings_locked } = tenant;
  return useQuery({
    queryKey: [tenant.id, "schemas", "refusals", { permissions, culture, cultures, settings_locked }],
    queryFn: () => api<RefusalRules>("GET", RULES),
  });
}

/** What a rule asks for, with what is chosen so far. `id`: nothing for a new one. */
export function useRefusalForm(
  id: string | null,
  object: string,
  { action, fields, guard }: Pick<Draft, "action" | "fields" | "guard">,
) {
  const { tenant, api } = useTenant();
  const { permissions, culture, cultures, settings_locked } = tenant;
  const chosen = { action, fields: fields.join(","), guard, ...(id === null && { object }) };
  const query = new URLSearchParams(Object.entries(chosen).filter(([, one]) => one)).toString();
  const path = id === null ? `${RULES}/form` : `${RULES}/${id}/form`;
  return useQuery({
    queryKey: [tenant.id, "schemas", "refusals", path, query, { permissions, culture, cultures, settings_locked }],
    queryFn: () => api<RefusalRuleForm>("GET", `${path}?${query}`),
    placeholderData: keepPreviousData,
  });
}
