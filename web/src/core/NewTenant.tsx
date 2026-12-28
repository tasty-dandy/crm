import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useNavigate } from "react-router";
import { request } from "../api/client.ts";
import { ApiError } from "../api/error.ts";
import type { Profile } from "../api/types/Profile.ts";
import type { TenantInput } from "../api/types/TenantInput.ts";
import { useAction } from "../api/useAction.ts";
import { Button, ErrorNote, TextInput } from "../ui/controls.tsx";
import { profileQuery } from "./queries.ts";
import { culture, t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";

/** Where whoever creates a tenant arrives: setting it comes first. */
export const settingsOf = ({ slug }: { slug: string }) => `/${slug}/reglages`;

interface Props {
  /** The customer account that it belongs to. */
  customer: string;
  /** Those the person already has. */
  known: string[];
  onCancel?: () => void;
  /** It takes longer, or failed: the profile tells where it is. */
  onUnfinished: () => void;
}

/** Creates a tenant, then enters it. */
export function NewTenant({ customer, known, onCancel, onUnfinished }: Props) {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const [name, setName] = useState("");
  const create = useAction({
    mutationFn: (body: TenantInput) => request<Profile>("POST", "/auth/tenants", { body }),
    onSuccess: async (profile) => {
      queryClient.setQueryData(profileQuery.queryKey, profile);
      const created = profile.tenants.find((tenant) => !known.includes(tenant.id));
      if (created) await navigate(settingsOf(created));
      else onUnfinished();
    },
    onError: async (error) => {
      // The last place, or the space, was taken meanwhile: these tell it.
      if (error instanceof ApiError && error.status === 409) {
        void queryClient.invalidateQueries({ queryKey: ["customer-use", customer] });
        await queryClient.invalidateQueries({ queryKey: profileQuery.queryKey });
      }
    },
  });
  const problem = problemOf(create.error, "name");
  return (
    <form
      className="stack tight"
      onSubmit={(event) => {
        event.preventDefault();
        if (!create.isPending) create.mutate({ name, culture, customer_id: customer });
      }}
    >
      <TextInput
        label={t.core.tenantName}
        help={t.core.tenantNameHelp}
        autoComplete="organization"
        required
        value={name}
        onChange={setName}
        error={problem}
      />
      {!problem && <ErrorNote error={create.error} />}
      <Button type="submit" primary busy={create.isPending}>
        {t.core.createThisTenant}
      </Button>
      {onCancel && <Button onClick={onCancel}>{t.common.cancel}</Button>}
    </form>
  );
}
