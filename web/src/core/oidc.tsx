import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { Link, useNavigate, useParams, useSearchParams } from "react-router";
import { request } from "../api/client.ts";
import { ApiError, isRefused } from "../api/error.ts";
import { openSession } from "../api/session.ts";
import type { Claim } from "../api/types/Claim.ts";
import type { Finished } from "../api/types/Finished.ts";
import type { FinishInput } from "../api/types/FinishInput.ts";
import type { NewSession } from "../api/types/NewSession.ts";
import type { ReturnAddress } from "../api/types/ReturnAddress.ts";
import type { ReturnInput } from "../api/types/ReturnInput.ts";
import type { SignInPage } from "../api/types/SignInPage.ts";
import type { StartedFlow } from "../api/types/StartedFlow.ts";
import type { StartInput } from "../api/types/StartInput.ts";
import type { Unclaimed } from "../api/types/Unclaimed.ts";
import { useAction } from "../api/useAction.ts";
import {
  Button,
  ErrorNote,
  Loading,
  PasswordInput,
  TextInput,
  usePageTitle,
} from "../ui/controls.tsx";
import { Icon } from "../ui/Icon.tsx";
import { opened, useCodeStep } from "./codes.ts";
import { CodeStep } from "./CodeStep.tsx";
import { Entrance } from "./Entrance.tsx";
import { forgetRedirection, outcomeOf, PROVIDERS_PAGE, type TestOutcome } from "./providers.ts";
import { profileQuery } from "./queries.ts";
import { basePath, usePlace } from "./site.ts";
import { useTenant } from "./tenant.ts";
import { t } from "../i18n/index.ts";

/** What this tab remembers while the person is at the provider. */
interface PendingFlow {
  flowToken: string;
  /** Given back by the provider: tells this flow from one left halfway. */
  state: string | null;
  /** Page that asked to sign in. */
  from: string;
  /** The one being tested, from the settings. */
  tested?: string;
}
const KEY = "crm.oidc";

function pendingFlow(): PendingFlow | null {
  const stored = sessionStorage.getItem(KEY);
  return stored ? (JSON.parse(stored) as PendingFlow) : null;
}

function leaveFor(flow: StartedFlow, to: Pick<PendingFlow, "from" | "tested">) {
  const state = new URL(flow.authorization_url).searchParams.get("state");
  const pending: PendingFlow = { flowToken: flow.flow_token, state, ...to };
  sessionStorage.setItem(KEY, JSON.stringify(pending));
  window.location.assign(flow.authorization_url);
}

/** Sends the person to a provider, then back to this page. */
export async function enterWith(input: StartInput, from?: string) {
  const flow = await request<StartedFlow>("POST", "/auth/oidc/start", { body: input });
  const { pathname, search } = window.location;
  leaveFor(flow, { from: from ?? pathname + search });
}

/** Sends an administrator to a provider, to see whether it works. */
export function useTest() {
  const { api, path } = useTenant();
  return useAction({
    mutationFn: async (id: string) => {
      const flow = await api<StartedFlow>("POST", `/oidc-providers/${id}/test`);
      leaveFor(flow, { from: path(PROVIDERS_PAGE), tested: id });
    },
  });
}

interface Props {
  page: SignInPage;
  /** Text of a button, with the name of the provider. */
  verb: (provider: string) => string;
  invitation?: string;
}

export function ProviderButtons({ page, verb, invitation }: Props) {
  const place = usePlace();
  const start = useAction({
    mutationFn: (providerId: string) =>
      enterWith(
        {
          tenant_id: page.id,
          provider_id: providerId,
          invitation: invitation ?? null,
          email: null,
        },
        invitation && `${basePath(place, page.slug)}/`,
      ),
  });
  const only = page.only_provider;
  const offered = page.providers.filter(({ id }) => !only || id === only);
  if (offered.length === 0) return null;
  return (
    <div className="stack tight">
      {!only && <span className="or">{t.core.or}</span>}
      {offered.map((provider) => (
        <Button
          key={provider.id}
          primary={Boolean(only)}
          busy={start.isPending}
          onClick={() => start.mutate(provider.id)}
        >
          <Icon name="key" />
          {verb(provider.name)}
        </Button>
      ))}
      <ErrorNote error={start.error} />
    </div>
  );
}

/** Page where providers send people back, always at the general address. */
export function ProviderReturn() {
  usePageTitle(t.core.signIn);
  const { providerId } = useParams();
  const [params] = useSearchParams();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const state = params.get("state");
  const code = params.get("code");
  // Read once: forgotten as soon as it is finished.
  const [started] = useState(() => {
    const pending = pendingFlow();
    return pending?.state === state ? pending : null;
  });
  const from = started?.from ?? "/";

  // A flow can only be finished once: never sent again.
  const finish = useQuery({
    queryKey: ["oidc-return", state],
    queryFn: async () => {
      const flowToken = started?.flowToken;
      if (state && !flowToken) {
        // Started at the address of a tenant, which finishes.
        const asked: ReturnInput = { state };
        const { origin } = await request<ReturnAddress>("POST", "/auth/oidc/return", { body: asked });
        if (origin && origin !== window.location.origin) {
          window.location.replace(origin + window.location.pathname + window.location.search);
          return null;
        }
      }
      if (params.has("error") || !state || !code || !flowToken || !providerId) {
        throw new ApiError(400, "unfinished");
      }
      const body: FinishInput = { provider_id: providerId, state, code, flow_token: flowToken };
      return request<Finished>("POST", "/auth/oidc/finish", { body });
    },
    retry: false,
    staleTime: Infinity,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
  });

  const testId = started?.tested;
  const unclaimed = finish.data && "unclaimed" in finish.data ? finish.data.unclaimed : null;
  useEffect(() => {
    if (finish.error && testId) {
      sessionStorage.removeItem(KEY);
      void navigate(`${from}/${testId}`, { replace: true, state: outcomeOf(finish.error) });
    }
    if (!finish.data) return;
    sessionStorage.removeItem(KEY);
    if ("unclaimed" in finish.data) return;
    if ("tested" in finish.data) {
      const outcome: TestOutcome = { tested: { ...finish.data.tested, id: testId! } };
      void navigate(from, { replace: true, state: outcome });
      return;
    }
    if ("token" in finish.data) {
      forgetRedirection();
      openSession(finish.data.token);
      queryClient.setQueryData(profileQuery.queryKey, opened(finish.data));
    }
    void navigate(from, { replace: true });
    // Only the answer matters here.
    // oxlint-disable-next-line react/exhaustive-deps
  }, [finish.data, finish.error]);

  if (unclaimed) return <FirstTime unclaimed={unclaimed} from={from} />;
  return (
    <Entrance title={t.core.signIn} intro={t.core.oneMoment}>
      {finish.error && !testId ? (
        <div className="stack">
          <ErrorNote error={finish.error} />
          <Link to={from}>{t.core.backToSignIn}</Link>
        </div>
      ) : (
        <Loading />
      )}
    </Entrance>
  );
}

/**
 * The provider knows the person, not the CRM. Their password tells which account
 * is theirs: an e-mail address alone would not prove it.
 */
function FirstTime({ unclaimed, from }: { unclaimed: Unclaimed; from: string }) {
  const texts = t.providers;
  const { token, provider } = unclaimed;
  usePageTitle(texts.first(provider));
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const [email, setEmail] = useState(unclaimed.email ?? "");
  const [password, setPassword] = useState("");
  const step = useCodeStep();
  const claim = useAction({
    mutationFn: (body: Claim) => request<NewSession>("POST", "/auth/oidc/claim", { body }),
    onSuccess: (session) => {
      forgetRedirection();
      openSession(session.token);
      queryClient.setQueryData(profileQuery.queryKey, opened(session));
    },
    onError: step.onError,
    onDone: () => void navigate(from, { replace: true }),
  });
  if (step.asked) {
    return (
      <Entrance title={texts.first(provider)} intro={texts.firstIntro}>
        <CodeStep
          error={claim.error}
          busy={claim.isPending}
          onCode={(code) => claim.mutate({ token, email, password, code })}
          onBack={() => {
            step.leave();
            claim.reset();
          }}
        />
      </Entrance>
    );
  }
  return (
    <Entrance title={texts.first(provider)} intro={texts.firstIntro}>
      <form
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          claim.mutate({ token, email, password, code: null });
        }}
      >
        <p>
          {unclaimed.email
            ? texts.recognized(provider, unclaimed.email)
            : texts.recognizedOnly(provider)}
        </p>
        <p>{texts.already(provider)}</p>
        {isRefused(claim.error, "wrong_credentials") ? (
          <p role="alert" className="banner alert">
            {t.core.wrongPassword}
          </p>
        ) : (
          <ErrorNote error={claim.error} />
        )}
        <TextInput
          label={t.core.email}
          type="email"
          autoComplete="username"
          required
          value={email}
          onChange={setEmail}
        />
        <PasswordInput
          label={t.core.password}
          autoComplete="current-password"
          required
          value={password}
          onChange={setPassword}
        />
        <div className="row">
          <Button type="submit" primary busy={claim.isPending}>
            {texts.link}
          </Button>
          <Link to={from}>{t.common.cancel}</Link>
        </div>
        <p className="muted">{texts.noAccess}</p>
      </form>
    </Entrance>
  );
}
