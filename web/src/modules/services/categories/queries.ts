import { useQuery, useQueryClient } from "@tanstack/react-query";
import type { ServiceCategories } from "../../../api/types/ServiceCategories.ts";
import { useAction } from "../../../api/useAction.ts";
import { useTenant } from "../../../core/tenant.ts";
import { culture } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";

const KEY = "service-categories";
export const CATEGORIES = "/services/categories";
export const categoryAddress = (id: string) => `${CATEGORIES}/${id}`;

/** Those of the company, for whoever sets its contracts. */
export function useCategories(enabled = true) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY],
    queryFn: () => api<ServiceCategories>("GET", CATEGORIES),
    enabled,
  });
}

/** A change of the categories, after which they are read again. */
export function useCategoryChange<Input, Output = unknown>(
  change: (calls: ReturnType<typeof useTenant>, input: Input) => Promise<Output>,
  onDone: (output: Output) => void,
) {
  const calls = useTenant();
  const queryClient = useQueryClient();
  return useAction<Output, Input>({
    mutationFn: (input) => change(calls, input),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: [calls.tenant.id, KEY] }),
    onDone,
  });
}

/** As the choices of a list. `NONE`: no category. */
export const NONE = "";
export const categoryChoices = (all: ServiceCategories | undefined) =>
  (all?.categories ?? [])
    .map(({ key, labels }) => ({ value: key, label: named(labels) }))
    .toSorted((a, b) => a.label.localeCompare(b.label, culture));
