import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { Link, useNavigate, useParams, useSearchParams } from "react-router";
import { request } from "../api/client.ts";
import { ApiError } from "../api/error.ts";
import { openSession } from "../api/session.ts";
import type { Finished } from "../api/types/Finished.ts";
import type { FinishInput } from "../api/types/FinishInput.ts";
import type { ReturnAddress } from "../api/types/ReturnAddress.ts";
import type { ReturnInput } from "../api/types/ReturnInput.ts";
import type { SignInPage } from "../api/types/SignInPage.ts";
import type { StartedFlow } from "../api/types/StartedFlow.ts";
import type { StartInput } from "../api/types/StartInput.ts";
import { useAction } from "../api/useAction.ts";
import { Button, ErrorNote, Loading, usePageTitle } from "../ui/controls.tsx";
import { Icon } from "../ui/Icon.tsx";
import { Entrance } from "./Entrance.tsx";
import { profileQuery } from "./queries.ts";
import { basePath, usePlace } from "./site.ts";
import { t } from "../i18n/index.ts";

/** What this tab remembers while the person is at the provider. */
interface PendingFlow {
  flowToken: string;
  /** Given back by the provider: tells this flow from one left halfway. */
  state: string | null;
  /** Page that asked to sign in. */
  from: string;
}
const KEY = "crm.oidc";

function pendingFlow(): PendingFlow | null {
  const stored = sessionStorage.getItem(KEY);
  return stored ? (JSON.parse(stored) as PendingFlow) : null;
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
    mutationFn: async (providerId: string) => {
      const body: StartInput = {
        tenant_id: page.id,
        provider_id: providerId,
        invitation: invitation ?? null,
      };
      const flow = await request<StartedFlow>("POST", "/auth/oidc/start", { body });
      const { pathname, search } = window.location;
      const from = invitation ? `${basePath(place, page.slug)}/` : pathname + search;
      const state = new URL(flow.authorization_url).searchParams.get("state");
      const pending: PendingFlow = { flowToken: flow.flow_token, state, from };
      sessionStorage.setItem(KEY, JSON.stringify(pending));
      window.location.assign(flow.authorization_url);
    },
  });
  if (page.providers.length === 0) return null;
  return (
    <div className="stack tight">
      <span className="or">{t.core.or}</span>
      {page.providers.map((provider) => (
        <Button key={provider.id} busy={start.isPending} onClick={() => start.mutate(provider.id)}>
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
  const pending = pendingFlow();
  const started = pending?.state === state ? pending : null;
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

  useEffect(() => {
    if (!finish.data) return;
    sessionStorage.removeItem(KEY);
    if ("token" in finish.data) {
      const { user, tenants, creations, can_create_tenants, token } = finish.data;
      openSession(token);
      queryClient.setQueryData(profileQuery.queryKey, { user, tenants, creations, can_create_tenants });
    }
    void navigate(from, { replace: true });
    // `from` was read before being removed: only the answer matters here.
    // oxlint-disable-next-line react/exhaustive-deps
  }, [finish.data]);

  return (
    <Entrance title={t.core.signIn} intro={t.core.oneMoment}>
      {finish.error ? (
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
