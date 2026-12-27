import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useLocation, useNavigate } from "react-router";
import { ApiError, request } from "../api/client.ts";
import type { Acceptance } from "../api/types/Acceptance.ts";
import type { InvitationPreview } from "../api/types/InvitationPreview.ts";
import type { NewSession } from "../api/types/NewSession.ts";
import { useAction } from "../api/useAction.ts";
import { Button, ErrorNote, Loading, PasswordInput, TextInput, usePageTitle } from "../ui/controls.tsx";
import { Entrance } from "./Entrance.tsx";
import { ProviderButtons } from "./oidc.tsx";
import { useOpenSession } from "./SignIn.tsx";
import { basePath, usePlace } from "./site.ts";

/** The token comes after « # » in the link: browsers never send that part. */
export function Invitation() {
  usePageTitle("Invitation");
  const token = useLocation().hash.slice(1);
  const preview = useQuery({
    queryKey: ["invitation", token],
    queryFn: () =>
      request<InvitationPreview>("POST", "/auth/invitation/preview", { body: { token } }),
    refetchOnWindowFocus: false,
  });
  if (preview.data) return <Accept token={token} invitation={preview.data} />;
  return (
    <Entrance title="Invitation" intro="Rejoignez votre équipe dans le CRM.">
      {preview.error ? (
        <div className="stack tight">
          <ErrorNote error={preview.error} />
          <p>Demandez un nouveau lien à la personne qui vous a invité.</p>
        </div>
      ) : (
        <Loading />
      )}
    </Entrance>
  );
}

function Accept({ token, invitation }: { token: string; invitation: InvitationPreview }) {
  const { tenant, email, role_name, has_account } = invitation;
  const open = useOpenSession();
  const navigate = useNavigate();
  const place = usePlace();
  const [name, setName] = useState("");
  const [password, setPassword] = useState("");
  const accept = useAction({
    mutationFn: (body: Acceptance) => request<NewSession>("POST", "/auth/invitation", { body }),
    onSuccess: async (session) => {
      open(session);
      await navigate(`${basePath(place, tenant.slug)}/`, { replace: true });
    },
  });
  const refused = accept.error instanceof ApiError && accept.error.status === 401;
  return (
    <Entrance
      title={`Rejoignez ${tenant.name}`}
      intro={`Vous êtes invité avec le rôle « ${role_name} ».`}
    >
      <div className="stack tight">
        <form
          className="stack tight"
          onSubmit={(event) => {
            event.preventDefault();
            if (accept.isPending) return;
            accept.mutate({ token, password, name: has_account ? null : name });
          }}
        >
          <div className="lines">
            <span className="muted">Invitation envoyée à</span>
            <strong>{email}</strong>
          </div>
          {!has_account && (
            <TextInput
              label="Votre nom"
              help="Il apparaîtra à côté de vos modifications."
              autoComplete="name"
              required
              value={name}
              onChange={setName}
            />
          )}
          {has_account ? (
            <PasswordInput
              label="Votre mot de passe"
              help="Celui que vous utilisez déjà dans le CRM."
              error={refused ? "Mot de passe incorrect." : null}
              autoComplete="current-password"
              required
              value={password}
              onChange={setPassword}
            />
          ) : (
            <PasswordInput
              label="Choisissez un mot de passe"
              help="12 caractères minimum."
              autoComplete="new-password"
              minLength={12}
              required
              value={password}
              onChange={setPassword}
            />
          )}
          {!refused && <ErrorNote error={accept.error} />}
          <Button type="submit" primary busy={accept.isPending}>
            {has_account ? `Rejoindre ${tenant.name}` : "Créer mon compte"}
          </Button>
        </form>
        <ProviderButtons page={tenant} verb="Rejoindre avec" invitation={token} />
      </div>
    </Entrance>
  );
}
