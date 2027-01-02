import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { Link } from "react-router";
import { request } from "../api/client.ts";
import { ApiError, isRefused } from "../api/error.ts";
import { openSession } from "../api/session.ts";
import type { Login } from "../api/types/Login.ts";
import type { NewSession } from "../api/types/NewSession.ts";
import type { SignInPage } from "../api/types/SignInPage.ts";
import { useAction } from "../api/useAction.ts";
import { Button, ErrorNote, LoadFailure, PasswordInput, TextInput, usePageTitle } from "../ui/controls.tsx";
import { opened, useCodeStep } from "./codes.ts";
import { CodeStep } from "./CodeStep.tsx";
import { Entrance } from "./Entrance.tsx";
import { ProviderButtons } from "./oidc.tsx";
import { useProviderByEmail } from "./ProviderByEmail.tsx";
import { GeneralLink, Moved } from "./moves.tsx";
import { profileQuery, signInPageQuery } from "./queries.ts";
import { usePlace } from "./site.ts";
import { t } from "../i18n/index.ts";

/** Remembers the session and who opened it. */
export function useOpenSession() {
  const queryClient = useQueryClient();
  return (session: NewSession) => {
    queryClient.clear();
    queryClient.setQueryData(profileQuery.queryKey, opened(session));
    openSession(session.token);
  };
}

/** Sign-in page of a tenant, shown at the address the person asked for. */
export function TenantSignIn({ slug }: { slug: string }) {
  const page = useQuery(signInPageQuery(slug));
  usePageTitle(page.data?.name ?? t.core.signIn);
  if (page.error instanceof ApiError && page.error.status === 404) {
    return (
      <Entrance title={t.core.unknownAddress} intro={t.core.unknownAddressIntro}>
        <div className="stack tight">
          <p>{t.core.unknownAddressHelp}</p>
          <PasswordSignIn />
        </div>
      </Entrance>
    );
  }
  if (page.error) {
    return (
      <Entrance title="CRM" intro={t.core.signInIntro}>
        <LoadFailure error={page.error} retry={() => void page.refetch()} />
      </Entrance>
    );
  }
  if (!page.data) return null;
  if (page.data.slug !== slug) return <Moved from={slug} to={page.data.slug} />;
  return (
    <Entrance title={page.data.name} intro={t.core.signInIntro}>
      <div className="stack tight">
        {page.data.only_provider ? (
          <ImposedProvider page={page.data} />
        ) : (
          <PasswordSignIn page={page.data} />
        )}
        {page.data.production && (
          <p>
            {t.environments.signInCopy}{" "}
            <GeneralLink page={`/${page.data.production.slug}`}>
              {t.environments.signInThere(page.data.production.name)}
            </GeneralLink>
          </p>
        )}
        {!page.data.only_provider && (
          <>
            <ProviderButtons page={page.data} verb={t.core.continueWith} />
            <LostPassword slug={slug} />
          </>
        )}
      </div>
    </Entrance>
  );
}

/** Its administrators still have their password and their code, for when it is down. */
function ImposedProvider({ page }: { page: SignInPage }) {
  const [down, setDown] = useState(false);
  const provider = page.providers.find(({ id }) => id === page.only_provider)?.name ?? "";
  return (
    <>
      <ProviderButtons page={page} verb={t.core.continueWith} />
      {down ? (
        <>
          <p className="banner info">{t.entrance.rescueHelp}</p>
          <PasswordSignIn redirects={false} />
          <LostPassword slug={page.slug} />
        </>
      ) : (
        <button type="button" className="link" onClick={() => setDown(true)}>
          {t.entrance.notWorking(provider)}
        </button>
      )}
    </>
  );
}

/** Sign-in page when the address names no tenant. */
export function AnySignIn() {
  usePageTitle(t.core.signIn);
  return (
    <Entrance title={t.core.welcome} intro={t.core.signInIntro}>
      <div className="stack tight">
        <PasswordSignIn />
        <p>
          {t.core.newHere} <Link to="/inscription">{t.core.signUpLink}</Link>
        </p>
        <p className="muted">{t.core.otherServices}</p>
        <LostPassword />
      </div>
    </Entrance>
  );
}

/** `slug` is that of the company whose page this is, if any. */
function LostPassword({ slug }: { slug?: string }) {
  if (!usePlace().site.sends_emails) return <p className="muted">{t.core.lostPassword}</p>;
  return (
    <p>
      <Link to="/mot-de-passe" state={slug ? { slug } : null}>
        {t.core.forgottenPassword}
      </Link>
    </p>
  );
}

/** `page` is that of the tenant whose address this is, if any. */
function PasswordSignIn({
  page = null,
  redirects = true,
}: {
  page?: SignInPage | null;
  /** Sends to their provider those whose e-mail address tells it. */
  redirects?: boolean;
}) {
  const open = useOpenSession();
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const provider = useProviderByEmail(page, password);
  const step = useCodeStep();
  const login = useAction({
    mutationFn: (body: Login) => request<NewSession>("POST", "/auth/login", { body }),
    onSuccess: open,
    onError: step.onError,
  });
  if (step.asked) {
    return (
      <CodeStep
        error={login.error}
        busy={login.isPending}
        onCode={(code) => login.mutate({ email, password, code })}
        onBack={() => {
          step.leave();
          login.reset();
        }}
      />
    );
  }
  const refused = isRefused(login.error, "wrong_credentials");
  return (
    <form
      className="stack tight"
      onSubmit={(event) => {
        event.preventDefault();
        if (!login.isPending) login.mutate({ email, password, code: null });
      }}
    >
      {refused ? (
        <p role="alert" className="banner alert">
          {t.core.wrongPassword}
        </p>
      ) : (
        <ErrorNote error={login.error} />
      )}
      <TextInput
        label={t.core.email}
        type="email"
        autoComplete="username"
        required
        value={email}
        onChange={setEmail}
        onBlur={(event) => {
          if (redirects && event.target.checkValidity()) provider.look(email);
        }}
      />
      {provider.note}
      <PasswordInput
        label={t.core.password}
        autoComplete="current-password"
        required
        value={password}
        onChange={setPassword}
      />
      <Button type="submit" primary busy={login.isPending}>
        {t.core.signInAction}
      </Button>
    </form>
  );
}
