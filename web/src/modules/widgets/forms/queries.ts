import { keepPreviousData, useQuery } from "@tanstack/react-query";
import type { Action } from "../../../api/types/Action.ts";
import type { Form } from "../../../api/types/Form.ts";
import type { FormCode } from "../../../api/types/FormCode.ts";
import type { FormDetail } from "../../../api/types/FormDetail.ts";
import type { FormDraft } from "../../../api/types/FormDraft.ts";
import type { FormPreview } from "../../../api/types/FormPreview.ts";
import type { ModuleAction } from "../../../api/types/ModuleAction.ts";
import { ApiError } from "../../../api/error.ts";
import { useTenant } from "../../../core/tenant.ts";
import { useSettled } from "../../../ui/useSettled.ts";
import { WIDGETS } from "../../records/queries.ts";

const FORMS = "/widgets/forms";
export const formAddress = (id: string) => `${FORMS}/${id}`;

/** Those of all the modules. */
export function useForms(enabled: boolean) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, WIDGETS, "forms"],
    queryFn: () => api<Form[]>("GET", FORMS),
    enabled,
  });
}

/** The action that makes one, as the server tells it. */
export function useAddForm() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, WIDGETS, "forms", "new", tenant.settings_locked],
    queryFn: () => api<Action<ModuleAction>>("GET", `${FORMS}/new`),
  });
}

export function useForm(id: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, WIDGETS, "forms", id],
    queryFn: () => api<FormDetail>("GET", formAddress(id)),
  });
}

/** What runs. */
export function useFormCode(id: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, WIDGETS, "forms", id, "code"],
    queryFn: () => api<FormCode>("GET", `${formAddress(id)}/code`),
  });
}

/** What a form that may not be saved would show, or what is wrong in it. */
export function useFormPreview(draft: FormDraft | null) {
  const { tenant, api } = useTenant();
  // As a text: the same code is the same question.
  const written = draft && JSON.stringify(draft);
  const asked = useSettled(written);
  const read = useQuery({
    queryKey: [tenant.id, WIDGETS, "forms", "preview", asked],
    queryFn: () => api<FormPreview>("POST", `${FORMS}/preview`, JSON.parse(asked!) as FormDraft),
    enabled: asked !== null,
    placeholderData: keepPreviousData,
    // Reading it again would run it again.
    refetchOnWindowFocus: false,
    retry: (count, error) => !(error instanceof ApiError) && count < 2,
    gcTime: 0,
  });
  return { ...read, current: written === asked && !read.isFetching };
}
