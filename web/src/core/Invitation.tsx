import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useLocation, useNavigate } from "react-router";
import { request } from "../api/client.ts";
import { ApiError } from "../api/error.ts";
import type { Acceptance } from "../api/types/Acceptance.ts";
import type { InvitationPreview } from "../api/types/InvitationPreview.ts";
import type { NewSession } from "../api/types/NewSession.ts";
import { useAction } from "../api/useAction.ts";
import { Button, ErrorNote, Loading, PasswordInput, TextInput, usePageTitle } from "../ui/controls.tsx";
import { Entrance } from "./Entrance.tsx";
import { ProviderButtons } from "./oidc.tsx";
import { useOpenSession } from "./SignIn.tsx";
import { basePath, usePlace } from "./site.ts";
import { t } from "../i18n/index.ts";
import { roleOf } from "./tenant.ts";

/** The token comes after « # » in the link: browsers never send that part. */
export function Invitation() {
  usePageTitle(t.core.invitation);
  const token = useLocation().hash.slice(1);
  const preview = useQuery({
    queryKey: ["invitation", token],
    queryFn: () =>
      request<InvitationPreview>("POST", "/auth/invitation/preview", { body: { token } }),
    refetchOnWindowFocus: false,
  });
  if (preview.data) return <Accept token={token} invitation={preview.data} />;
  return (
    <Entrance title={t.core.invitation} intro={t.core.invitationIntro}>
      {preview.error ? (
        <div className="stack tight">
          <ErrorNote error={preview.error} />
          <p>{t.core.askNewLink}</p>
        </div>
      ) : (
        <Loading />
      )}
    </Entrance>
  );
}

function Accept({ token, invitation }: { token: string; invitation: InvitationPreview }) {
  const { tenant, email, has_account } = invitation;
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
      title={t.core.join(tenant.name)}
      intro={t.core.invitedAs(roleOf(invitation))}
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
            <span className="muted">{t.core.invitationSentTo}</span>
            <strong>{email}</strong>
          </div>
          {!has_account && (
            <TextInput
              label={t.core.yourName}
              help={t.core.yourNameHelp}
              autoComplete="name"
              required
              value={name}
              onChange={setName}
            />
          )}
          {has_account ? (
            <PasswordInput
              label={t.core.yourPassword}
              help={t.core.yourPasswordHelp}
              error={refused ? t.core.yourPasswordWrong : null}
              autoComplete="current-password"
              required
              value={password}
              onChange={setPassword}
            />
          ) : (
            <PasswordInput
              label={t.core.choosePassword}
              help={t.core.passwordHelp}
              autoComplete="new-password"
              minLength={12}
              required
              value={password}
              onChange={setPassword}
            />
          )}
          {!refused && <ErrorNote error={accept.error} />}
          <Button type="submit" primary busy={accept.isPending}>
            {has_account ? t.core.joinAction(tenant.name) : t.core.createAccount}
          </Button>
        </form>
        <ProviderButtons page={tenant} verb={t.core.joinWith} invitation={token} />
      </div>
    </Entrance>
  );
}
