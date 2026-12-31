import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { request } from "../api/client.ts";
import { ApiError } from "../api/error.ts";
import type { CustomerInput } from "../api/types/CustomerInput.ts";
import type { Profile } from "../api/types/Profile.ts";
import { useAction } from "../api/useAction.ts";
import { Button, ErrorNote, TextInput } from "../ui/controls.tsx";
import { profileQuery } from "./queries.ts";
import { t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";

/**
 * Creates the customer account that will bring together the person's tenants. A
 * guest may have been meant to join a tenant instead.
 */
export function NewCustomer({ guest = false }: { guest?: boolean }) {
  const queryClient = useQueryClient();
  const [name, setName] = useState("");
  const create = useAction({
    mutationFn: (body: CustomerInput) => request<Profile>("POST", "/auth/customers", { body }),
    onSuccess: (profile) => {
      queryClient.setQueryData(profileQuery.queryKey, profile);
    },
    onError: async (error) => {
      // Created meanwhile in another tab: the profile shows it.
      if (error instanceof ApiError && error.status === 409) {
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
        if (!create.isPending) create.mutate({ name });
      }}
    >
      <TextInput
        label={t.core.customerName}
        autoComplete="organization"
        required
        value={name}
        onChange={setName}
        error={problem}
      />
      {!problem && <ErrorNote error={create.error} />}
      <Button type="submit" primary busy={create.isPending}>
        {t.core.createCustomer}
      </Button>
      {guest && <p className="muted">{t.core.expectingTenant}</p>}
    </form>
  );
}
