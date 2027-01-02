import { useQuery } from "@tanstack/react-query";
import { type ReactNode, useState } from "react";
import { useLocation, useNavigate } from "react-router";
import { request } from "../api/client.ts";
import { isRefused } from "../api/error.ts";
import type { Acceptance } from "../api/types/Acceptance.ts";
import type { CustomerInvitationPreview } from "../api/types/CustomerInvitationPreview.ts";
import type { InvitationPreview } from "../api/types/InvitationPreview.ts";
import type { NewSession } from "../api/types/NewSession.ts";
import { useAction } from "../api/useAction.ts";
import { Button, ErrorNote, Loading, PasswordInput, TextInput, usePageTitle } from "../ui/controls.tsx";
import { useCodeStep } from "./codes.ts";
import { CodeStep } from "./CodeStep.tsx";
import { customerPath } from "./customers.ts";
import { Entrance } from "./Entrance.tsx";
import { useTermsBox } from "./legal.tsx";
import { ProviderButtons } from "./oidc.tsx";
import { useOpenSession } from "./SignIn.tsx";
import { basePath, usePlace } from "./site.ts";
import { t } from "../i18n/index.ts";
import { profileOf } from "./tenant.ts";

/** The token comes after « # » in the link: browsers never send that part. */
export function Invitation() {
  usePageTitle(t.core.invitation);
  const token = useLocation().hash.slice(1);
  return token.startsWith("adm_") ? <ToCustomer token={token} /> : <ToTenant token={token} />;
}

function usePreview<Preview>(token: string, path: string) {
  return useQuery({
    queryKey: ["invitation", token],
    queryFn: () => request<Preview>("POST", `${path}/preview`, { body: { token } }),
    refetchOnWindowFocus: false,
  });
}

/** Nothing to accept, yet or at all. */
function Waiting({ error }: { error: unknown }) {
  return (
    <Entrance title={t.core.invitation} intro={t.core.invitationIntro}>
      {error ? (
        <div className="stack tight">
          <ErrorNote error={error} />
          {!isRefused(error, "no_password") && <p>{t.core.askNewLink}</p>}
        </div>
      ) : (
        <Loading />
      )}
    </Entrance>
  );
}

/** To work in a tenant. */
function ToTenant({ token }: { token: string }) {
  const place = usePlace();
  const path = "/auth/invitation";
  const preview = usePreview<InvitationPreview>(token, path);
  if (!preview.data) return <Waiting error={preview.error} />;
  const { tenant, email, has_account } = preview.data;
  return (
    <Entrance title={t.core.join(tenant.name)} intro={t.core.invitedAs(profileOf(preview.data))}>
      <div className="stack tight">
        {/* A password would not open it. */}
        {!tenant.only_provider && (
          <Accept
            token={token}
            path={path}
            email={email}
            hasAccount={has_account}
            next={`${basePath(place, tenant.slug)}/`}
          >
            {has_account ? t.core.joinAction(tenant.name) : t.core.createAccount}
          </Accept>
        )}
        <ProviderButtons page={tenant} verb={t.core.joinWith} invitation={token} />
      </div>
    </Entrance>
  );
}

/** To administer a customer account with others. */
function ToCustomer({ token }: { token: string }) {
  const path = "/auth/customer-invitation";
  const preview = usePreview<CustomerInvitationPreview>(token, path);
  if (!preview.data) return <Waiting error={preview.error} />;
  const { customer, customer_id, inviter, email, has_account } = preview.data;
  const texts = t.customers.admins;
  return (
    <Entrance title={texts.join(customer)} intro={texts.invitedBy(inviter)}>
      <Accept
        token={token}
        path={path}
        email={email}
        hasAccount={has_account}
        next={customerPath(customer_id)}
      >
        {has_account ? texts.accept : t.core.signUpAction}
      </Accept>
    </Entrance>
  );
}

function Accept({
  token,
  path,
  email,
  hasAccount,
  next,
  children,
}: {
  token: string;
  path: string;
  email: string;
  hasAccount: boolean;
  /** Where the person arrives. */
  next: string;
  /** What the button says. */
  children: ReactNode;
}) {
  const open = useOpenSession();
  const navigate = useNavigate();
  const [name, setName] = useState("");
  const [password, setPassword] = useState("");
  const step = useCodeStep();
  const accept = useAction({
    mutationFn: (body: Acceptance) => request<NewSession>("POST", path, { body }),
    onSuccess: async (session) => {
      open(session);
      await navigate(next, { replace: true });
    },
    onError: step.onError,
  });
  const terms = useTermsBox(accept.error);
  if (step.asked) {
    return (
      <CodeStep
        error={accept.error}
        busy={accept.isPending}
        onCode={(code) => accept.mutate({ token, password, name: null, code, terms: null })}
        onBack={() => {
          step.leave();
          accept.reset();
        }}
      />
    );
  }
  const refused = isRefused(accept.error, "wrong_credentials");
  return (
    <form
      className="stack tight"
      onSubmit={(event) => {
        event.preventDefault();
        if (accept.isPending) return;
        const mine = hasAccount ? { name: null, terms: null } : { name, terms: terms.accepted };
        accept.mutate({ token, password, code: null, ...mine });
      }}
    >
      <div className="lines">
        <span className="muted">{t.core.invitationSentTo}</span>
        <strong>{email}</strong>
      </div>
      {!hasAccount && (
        <TextInput
          label={t.core.yourName}
          help={t.core.yourNameHelp}
          autoComplete="name"
          required
          value={name}
          onChange={setName}
        />
      )}
      {hasAccount ? (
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
      {/* Whoever has an account accepts them once they are in. */}
      {!hasAccount && terms.box}
      {!refused && !terms.told && <ErrorNote error={accept.error} />}
      <Button type="submit" primary busy={accept.isPending}>
        {children}
      </Button>
    </form>
  );
}
