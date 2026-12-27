import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { Link, useNavigate, useParams, useSearchParams } from "react-router";
import { ApiError, request } from "../api/client.ts";
import { openSession } from "../api/session.ts";
import type { Finished } from "../api/types/Finished.ts";
import type { FinishInput } from "../api/types/FinishInput.ts";
import type { SignInPage } from "../api/types/SignInPage.ts";
import type { StartedFlow } from "../api/types/StartedFlow.ts";
import type { StartInput } from "../api/types/StartInput.ts";
import { useAction } from "../api/useAction.ts";
import { Button, ErrorNote, Loading, usePageTitle } from "../ui/controls.tsx";
import { Icon } from "../ui/Icon.tsx";
import { Entrance } from "./Entrance.tsx";
import { profileQuery } from "./queries.ts";

/** What this tab remembers while the person is at the provider. */
interface PendingFlow {
  flowToken: string;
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
  verb: string;
  invitation?: string;
}

export function ProviderButtons({ page, verb, invitation }: Props) {
  const start = useAction({
    mutationFn: async (providerId: string) => {
      const body: StartInput = {
        tenant_id: page.id,
        provider_id: providerId,
        invitation: invitation ?? null,
      };
      const flow = await request<StartedFlow>("POST", "/auth/oidc/start", { body });
      const { pathname, search } = window.location;
      const from = invitation ? `/${page.slug}` : pathname + search;
      const pending: PendingFlow = { flowToken: flow.flow_token, from };
      sessionStorage.setItem(KEY, JSON.stringify(pending));
      window.location.assign(flow.authorization_url);
    },
  });
  if (page.providers.length === 0) return null;
  return (
    <div className="stack tight">
      <span className="or">ou</span>
      {page.providers.map((provider) => (
        <Button key={provider.id} busy={start.isPending} onClick={() => start.mutate(provider.id)}>
          <Icon name="key" />
          {verb} {provider.name}
        </Button>
      ))}
      <ErrorNote error={start.error} />
    </div>
  );
}

/** Page where providers send people back. */
export function ProviderReturn() {
  usePageTitle("Connexion");
  const { providerId } = useParams();
  const [params] = useSearchParams();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const state = params.get("state");
  const code = params.get("code");
  const from = pendingFlow()?.from ?? "/";

  // A flow can only be finished once: never sent again.
  const finish = useQuery({
    queryKey: ["oidc-return", state],
    queryFn: async () => {
      const flowToken = pendingFlow()?.flowToken;
      if (params.has("error") || !state || !code || !flowToken || !providerId) {
        throw new ApiError(400, "La connexion n'a pas abouti. Recommencez.");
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
      const { user, tenants, can_create_tenants, token } = finish.data;
      openSession(token);
      queryClient.setQueryData(profileQuery.queryKey, { user, tenants, can_create_tenants });
    }
    void navigate(from, { replace: true });
    // `from` was read before being removed: only the answer matters here.
    // oxlint-disable-next-line react/exhaustive-deps
  }, [finish.data]);

  return (
    <Entrance title="Connexion" intro="Encore un instant.">
      {finish.error ? (
        <div className="stack">
          <ErrorNote error={finish.error} />
          <Link to={from}>Revenir à la connexion</Link>
        </div>
      ) : (
        <Loading />
      )}
    </Entrance>
  );
}
