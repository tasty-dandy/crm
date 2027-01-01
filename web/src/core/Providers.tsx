import { type ReactNode, useState } from "react";
import { useLocation, useNavigate } from "react-router";
import type { OidcProvider } from "../api/types/OidcProvider.ts";
import type { OidcProviderUpdate } from "../api/types/OidcProviderUpdate.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import {
  Button,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  Opener,
  usePageTitle,
} from "../ui/controls.tsx";
import { dayOf } from "../ui/format.ts";
import { Icon } from "../ui/Icon.tsx";
import { EntranceRules, useEntranceRules } from "./EntranceRules.tsx";
import { useTest } from "./oidc.tsx";
import { PROVIDERS_PAGE, type TestOutcome } from "./providers.ts";
import { useProviders, useRefresh } from "./queries.ts";
import { useTenant } from "./tenant.ts";

/** How people sign in: with their password, or with a service they already use. */
export function Providers() {
  const texts = t.providers;
  usePageTitle(texts.title);
  const { tenant, path } = useTenant();
  const providers = useProviders();
  const imposed = useEntranceRules().data?.only_provider;
  // The frame of the settings says whom they are for.
  if (!tenant.is_admin) return null;
  if (providers.error) {
    return <LoadFailure error={providers.error} retry={() => void providers.refetch()} />;
  }
  if (!providers.data) return <Loading />;
  return (
    <>
      <Tested providers={providers.data} />
      <p className="muted">{texts.intro(tenant.name)}</p>
      <ul className="stack tight">
        <li className="card row apart">
          <span className="lines grow">
            <strong>{t.core.password}</strong>
            <span className="muted">{texts.passwordHelp}</span>
          </span>
          <span className="muted">{imposed ? t.entrance.passwordForAdmins : t.roles.always}</span>
        </li>
        {providers.data.map((provider) => (
          <Card key={provider.id} provider={provider} />
        ))}
      </ul>
      <div className="row">
        <LinkButton primary writes to={path(`${PROVIDERS_PAGE}/nouveau`)}>
          <Icon name="plus" /> {texts.add}
        </LinkButton>
      </div>
      <EntranceRules />
    </>
  );
}

function useOffer(provider: OidcProvider, onDone?: () => void) {
  const { api } = useTenant();
  const { id, name, client_id } = provider;
  return useAction({
    mutationFn: () => {
      const body: OidcProviderUpdate = {
        name,
        client_id,
        client_secret: null,
        active: true,
        domains: null,
      };
      return api<OidcProvider>("PUT", `/oidc-providers/${id}`, body);
    },
    onSettled: useRefresh(),
    ...(onDone && { onDone }),
  });
}

function Card({ provider }: { provider: OidcProvider }) {
  const texts = t.providers;
  const { path } = useTenant();
  const test = useTest();
  const offer = useOffer(provider);
  const { id, name, active, tested_at, people, domains } = provider;
  const state: [string, string] = active
    ? ["customer", texts.offered]
    : tested_at
      ? ["inactive", texts.notOffered]
      : ["prospect", texts.toTest];
  const details: ReactNode[] = [
    active || people.length ? texts.people(people.length) : null,
    tested_at ? texts.testedOn(dayOf(tested_at)) : active ? texts.testAgain : texts.testFirst,
    !active && tested_at ? texts.hidden : null,
  ];
  return (
    <li className="card stack tight opens">
      <div className="row apart">
        <span className="lines grow sentence">
          <span className="row">
            <strong>
              <Opener to={path(`${PROVIDERS_PAGE}/${id}`)}>{name}</Opener>
            </strong>
            <span className={`chip ${state[0]}`}>{state[1]}</span>
          </span>
          <span className="muted">{details.filter(Boolean).join(" ")}</span>
          {domains.length > 0 && (
            <span className="muted">{domains.map((domain) => `@${domain}`).join(", ")}</span>
          )}
        </span>
        <span className="row">
          {!active && tested_at && (
            <Button
              primary
              writes
              busy={offer.isPending}
              aria-label={texts.offerThis(name)}
              onClick={() => offer.mutate()}
            >
              {texts.offer}
            </Button>
          )}
          <Button
            writes
            busy={test.isPending}
            aria-label={texts.testThis(name)}
            onClick={() => test.mutate(id)}
          >
            {texts.test}
          </Button>
          <Icon name="right" />
        </span>
      </div>
      <ErrorNote error={test.error ?? offer.error} />
    </li>
  );
}

/** Back from a test that went well. */
function Tested({ providers }: { providers: OidcProvider[] }) {
  const { tested } = (useLocation().state as TestOutcome | null) ?? {};
  const provider = providers.find(({ id }) => id === tested?.id);
  return tested && provider ? <TestPassed provider={provider} identity={tested} /> : null;
}

function TestPassed({
  provider,
  identity,
}: {
  provider: OidcProvider;
  identity: NonNullable<TestOutcome["tested"]>;
}) {
  const texts = t.providers;
  const { tenant } = useTenant();
  const navigate = useNavigate();
  const [offeredAlready] = useState(provider.active);
  // Told once: gone after a reload too.
  const close = () => void navigate(".", { replace: true, state: null });
  const offer = useOffer(provider, close);
  const who = [identity.name, identity.email].filter(Boolean).join(", ");
  return (
    <section className="banner good" aria-labelledby="tested">
      <div className="stack tight">
        <h2 id="tested">{texts.works(provider.name)}</h2>
        <p>{who ? texts.recognized(provider.name, who) : texts.recognizedOnly(provider.name)}</p>
        {!offeredAlready && <p>{texts.canOffer(provider.name, tenant.name)}</p>}
        <ErrorNote error={offer.error} />
        <div className="row">
          {!offeredAlready && (
            <Button primary writes busy={offer.isPending} onClick={() => offer.mutate()}>
              {texts.offerToAll}
            </Button>
          )}
          <Button onClick={close}>{offeredAlready ? t.common.close : texts.later}</Button>
        </div>
      </div>
    </section>
  );
}
