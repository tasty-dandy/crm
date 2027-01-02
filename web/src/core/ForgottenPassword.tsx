import { useQuery } from "@tanstack/react-query";
import { type ReactNode, useState } from "react";
import { Link, useLocation, useNavigate } from "react-router";
import { request } from "../api/client.ts";
import { isRefused } from "../api/error.ts";
import type { ForgottenPassword as Asked } from "../api/types/ForgottenPassword.ts";
import type { Login } from "../api/types/Login.ts";
import type { NewSession } from "../api/types/NewSession.ts";
import type { PasswordLinkPreview } from "../api/types/PasswordLinkPreview.ts";
import type { PasswordReset } from "../api/types/PasswordReset.ts";
import { useAction } from "../api/useAction.ts";
import { culture, languageOf, t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";
import {
  Button,
  ErrorNote,
  LoadFailure,
  Loading,
  PasswordInput,
  TextInput,
  usePageTitle,
} from "../ui/controls.tsx";
import { CodeStep } from "./CodeStep.tsx";
import { Entrance } from "./Entrance.tsx";
import { useOpenSession } from "./SignIn.tsx";
import { usePlace } from "./site.ts";

export const FORGOTTEN_PAGE = "/mot-de-passe";

/** The company whose page it was asked from, if it was one. */
export interface AskedFrom {
  slug: string;
}

/** The token comes after « # » in the link: browsers never send that part. */
export function ForgottenPassword() {
  const token = useLocation().hash.slice(1);
  return token ? <Choose key={token} token={token} /> : <Ask />;
}

function BackToSignIn({ slug }: { slug: string | undefined }) {
  const place = usePlace();
  return (
    <p>
      <Link to={slug && !place.slug ? `/${slug}` : "/"}>{t.core.backToSignIn}</Link>
    </p>
  );
}

function Ask() {
  usePageTitle(t.core.forgottenTitle);
  const { site } = usePlace();
  const slug = useSlug();
  return (
    <Entrance title={t.core.forgottenTitle} intro={t.core.forgottenIntro}>
      <div className="stack tight">
        {site.sends_emails ? <AskForm /> : <p>{t.core.lostPassword}</p>}
        <BackToSignIn slug={slug} />
      </div>
    </Entrance>
  );
}

function useSlug(): string | undefined {
  const place = usePlace();
  const from = useLocation().state as AskedFrom | null;
  return place.slug ?? from?.slug;
}

function AskForm({ button = t.core.sendMeLink }: { button?: string }) {
  const slug = useSlug();
  const [email, setEmail] = useState("");
  const ask = useAction({
    mutationFn: (body: Asked) => request<void>("POST", "/auth/password/forgotten", { body }),
  });
  if (ask.isSuccess) {
    return (
      <>
        <output className="banner good">{t.core.linkMaySent(ask.variables.email.trim())}</output>
        <p className="muted">{t.core.nothingReceived}</p>
      </>
    );
  }
  const problem = problemOf(ask.error, "email");
  return (
    <form
      className="stack tight"
      onSubmit={(event) => {
        event.preventDefault();
        ask.mutate({ email, language: languageOf(culture), slug: slug ?? null });
      }}
    >
      {!problem && <ErrorNote error={ask.error} />}
      <TextInput
        label={t.core.email}
        type="email"
        autoComplete="username"
        required
        value={email}
        onChange={setEmail}
        error={problem}
      />
      <Button type="submit" primary busy={ask.isPending}>
        {button}
      </Button>
    </form>
  );
}

function Frame({ intro, children }: { intro: string; children: ReactNode }) {
  usePageTitle(t.core.newPasswordTitle);
  return (
    <Entrance title={t.core.newPasswordTitle} intro={intro}>
      <div className="stack tight">{children}</div>
    </Entrance>
  );
}

/** With the link that came by e-mail. */
function Choose({ token }: { token: string }) {
  const open = useOpenSession();
  const navigate = useNavigate();
  const [password, setPassword] = useState("");
  const preview = useQuery({
    queryKey: ["password-link", token],
    queryFn: () =>
      request<PasswordLinkPreview>("POST", "/auth/password/reset/preview", { body: { token } }),
    refetchOnWindowFocus: false,
  });
  const enter = async (session: NewSession) => {
    open(session);
    await navigate("/", { replace: true });
  };
  const reset = useAction({
    mutationFn: (body: PasswordReset) =>
      request<NewSession | null>("POST", "/auth/password/reset", { body }),
    onSuccess: async (session) => {
      if (session) await enter(session);
    },
  });
  // The link proves their address, not that they have their phone.
  const login = useAction({
    mutationFn: (body: Login) => request<NewSession>("POST", "/auth/login", { body }),
    onSuccess: enter,
  });
  const over = [preview.error, reset.error].some((error) =>
    isRefused(error, "invalid_password_link"),
  );
  if (over) {
    return (
      <Frame intro={t.core.forgottenIntro}>
        <p role="alert" className="banner alert">
          {t.reasons.invalid_password_link}
        </p>
        <AskForm button={t.core.sendMeNewLink} />
        <BackToSignIn slug={undefined} />
      </Frame>
    );
  }
  if (!preview.data) {
    return (
      <Frame intro={t.core.forgottenIntro}>
        {preview.error ? (
          <LoadFailure error={preview.error} retry={() => void preview.refetch()} />
        ) : (
          <Loading />
        )}
      </Frame>
    );
  }
  const { email } = preview.data;
  if (reset.data === null) {
    return (
      <Frame intro={t.core.newPasswordFor(email)}>
        <CodeStep
          error={login.error}
          busy={login.isPending}
          onCode={(code) => login.mutate({ email, password, code })}
          onBack={() => void navigate("/", { replace: true })}
        />
      </Frame>
    );
  }
  const problem = problemOf(reset.error, "password");
  return (
    <Frame intro={t.core.newPasswordFor(email)}>
      <form
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          reset.mutate({ token, password });
        }}
      >
        {/* For what keeps the passwords of the browser. */}
        <input type="text" hidden readOnly autoComplete="username" value={email} />
        <PasswordInput
          label={t.core.choosePassword}
          help={t.core.passwordHelp}
          autoComplete="new-password"
          minLength={12}
          required
          value={password}
          onChange={setPassword}
          error={problem}
        />
        <p className="muted">{t.core.closesSessions}</p>
        {!problem && <ErrorNote error={reset.error} />}
        <Button type="submit" primary busy={reset.isPending}>
          {t.core.saveAndSignIn}
        </Button>
      </form>
    </Frame>
  );
}
