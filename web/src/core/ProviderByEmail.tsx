import { useEffect, useRef } from "react";
import { request } from "../api/client.ts";
import type { FindInput } from "../api/types/FindInput.ts";
import type { FoundProvider } from "../api/types/FoundProvider.ts";
import type { SignInPage } from "../api/types/SignInPage.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { Button, ErrorNote } from "../ui/controls.tsx";
import { Icon } from "../ui/Icon.tsx";
import { enterWith } from "./oidc.tsx";
import { rememberRedirection, wasRedirected } from "./providers.ts";

/**
 * Sends people to their provider as soon as their e-mail address tells which one
 * it is. Only once: whoever comes back may prefer their password, or have to use
 * it if the provider does not work any more.
 */
export function useProviderByEmail(page: SignInPage | null, password: string) {
  const typing = useRef(false);
  useEffect(() => {
    typing.current = password !== "";
  }, [password]);
  const enter = useAction({
    mutationFn: ({ found, email }: { found: FoundProvider; email: string }) => {
      rememberRedirection(email);
      const { tenant_id, provider_id } = found;
      return enterWith({ tenant_id, provider_id, invitation: null, email });
    },
  });
  const find = useAction({
    mutationFn: (body: FindInput) => request<FoundProvider[]>("POST", "/auth/oidc/find", { body }),
  });
  const asked = find.variables?.email;

  const look = (typed: string) => {
    const email = typed.trim();
    if (!email || email === asked || (page && !page.by_email)) return;
    find.mutate(
      { email, tenant_id: page?.id ?? null },
      {
        // Not called if they left the page meanwhile.
        onSuccess: (list) => {
          const [found, ...others] = list;
          if (!found || others.length || typing.current) return;
          if (!wasRedirected(email)) enter.mutate({ found, email });
        },
      },
    );
  };

  const list = find.data ?? [];
  const note = list.length > 0 && (
    <div className="stack tight">
      {enter.isPending || enter.isSuccess ? (
        <output className="banner info">{t.providers.going(enter.variables.found.provider)}</output>
      ) : (
        list.map((found) => (
          <Button
            key={found.provider_id}
            primary
            onClick={() => enter.mutate({ found, email: asked! })}
          >
            <Icon name="key" />
            {list.length > 1
              ? t.providers.goToTenant(found.provider, found.tenant)
              : t.providers.goTo(found.provider)}
          </Button>
        ))
      )}
      <ErrorNote error={enter.error} />
    </div>
  );
  return { look, note };
}
