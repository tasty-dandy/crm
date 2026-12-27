import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useNavigate } from "react-router";
import { request } from "../api/client.ts";
import type { Profile } from "../api/types/Profile.ts";
import type { TenantInput } from "../api/types/TenantInput.ts";
import { useAction } from "../api/useAction.ts";
import { Button, ErrorNote, problemOf, TextInput } from "../ui/controls.tsx";
import { profileQuery } from "./queries.ts";

/** Creates a tenant, then enters it. `known` are those the person already has. */
export function NewTenant({ known, onCancel }: { known: string[]; onCancel?: () => void }) {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const [name, setName] = useState("");
  const create = useAction({
    mutationFn: (body: TenantInput) => request<Profile>("POST", "/auth/tenants", { body }),
    onSuccess: async (profile) => {
      queryClient.setQueryData(profileQuery.queryKey, profile);
      const created = profile.tenants.find((tenant) => !known.includes(tenant.id));
      if (created) await navigate(`/${created.slug}`);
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
        label="Nom de l'entreprise"
        help="Son adresse dans le CRM en sera tirée. Vous en serez l'administrateur."
        autoComplete="organization"
        required
        value={name}
        onChange={setName}
        error={problem}
      />
      {!problem && <ErrorNote error={create.error} />}
      <Button type="submit" primary busy={create.isPending}>
        Créer l'entreprise
      </Button>
      {onCancel && <Button onClick={onCancel}>Annuler</Button>}
    </form>
  );
}
