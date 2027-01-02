import { useInfiniteQuery, useQuery, useQueryClient } from "@tanstack/react-query";
import type { Action } from "../../api/types/Action.ts";
import type { FormDeed } from "../../api/types/FormDeed.ts";
import type { PublicForm } from "../../api/types/PublicForm.ts";
import type { PublicFormDeposits } from "../../api/types/PublicFormDeposits.ts";
import type { PublicFormObject } from "../../api/types/PublicFormObject.ts";
import type { PublicFormView } from "../../api/types/PublicFormView.ts";
import type { ReceiverView } from "../../api/types/ReceiverView.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";

const KEY = "public forms";
export const FORMS = "/public_forms/forms";
export const addressOf = (id: string) => `${FORMS}/${id}`;

/** Those of all the modules. */
export function usePublicForms() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY],
    queryFn: () => api<PublicFormView[]>("GET", FORMS),
    // What listens to them is set elsewhere.
    refetchOnMount: "always",
  });
}

/** What can be done without one. */
export function usePublicFormActions() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "actions"],
    queryFn: () => api<Action<FormDeed>[]>("GET", `${FORMS}/actions`),
    staleTime: 0,
  });
}

/** The records that the forms of a module can be about, with what can be asked. */
export function useFormObjects(module: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "objects", module],
    queryFn: () =>
      api<PublicFormObject[]>("GET", `/public_forms/modules/${encodeURIComponent(module)}/objects`),
    // Fields and rules are set elsewhere.
    refetchOnMount: "always",
  });
}

/** As a visitor would see it. */
export function usePreview(id: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "preview", id],
    queryFn: () => api<PublicForm>("GET", `${addressOf(id)}/preview`),
    staleTime: 0,
  });
}

/** Its address here, for an administrator. */
export function useFormAddress(id: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "address", id],
    queryFn: () => api<ReceiverView>("GET", `${addressOf(id)}/address`),
    staleTime: 0,
  });
}

/** What visitors sent, the last one first. */
export function useDeposits(id: string) {
  const { tenant, api } = useTenant();
  return useInfiniteQuery({
    queryKey: [tenant.id, KEY, "deposits", id],
    queryFn: ({ pageParam }) => {
      const before = pageParam ? `?${new URLSearchParams({ before: pageParam })}` : "";
      return api<PublicFormDeposits>("GET", `${addressOf(id)}/deposits${before}`);
    },
    initialPageParam: null as string | null,
    getNextPageParam: ({ items, more }) => (more ? (items.at(-1)?.id ?? null) : null),
    // They come by themselves.
    refetchInterval: 10_000,
  });
}

/** A change of a form, after which all that shows it is read again. */
export function useFormChange<Input, Output>(
  change: (input: Input) => Promise<Output>,
  onDone?: (output: Output) => void,
) {
  const { tenant } = useTenant();
  const client = useQueryClient();
  const again = () =>
    Promise.all([
      client.invalidateQueries({ queryKey: [tenant.id, KEY] }),
      // Its event is made with it.
      client.invalidateQueries({ queryKey: [tenant.id, "schemas"] }),
    ]);
  return useAction({
    mutationFn: change,
    onSuccess: again,
    ...(onDone && { onDone }),
  });
}
