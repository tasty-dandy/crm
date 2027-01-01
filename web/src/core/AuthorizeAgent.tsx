/**
 * An agent, such as Claude, sends the person here (see `agents.rs`). They say where it works
 * and with which access profile, then go back to it. Only at the general address: the same
 * for every tenant.
 */
import { useQuery } from "@tanstack/react-query";
import { type ReactNode, useState } from "react";
import { useSearchParams } from "react-router";
import { request } from "../api/client.ts";
import { ApiError, isRefused } from "../api/error.ts";
import { useToken } from "../api/session.ts";
import type { AccessProfile } from "../api/types/AccessProfile.ts";
import type { AccessProfileInput } from "../api/types/AccessProfileInput.ts";
import type { AgentAuthorization } from "../api/types/AgentAuthorization.ts";
import type { AgentRequest } from "../api/types/AgentRequest.ts";
import type { AgentTenant } from "../api/types/AgentTenant.ts";
import type { AskingAgent } from "../api/types/AskingAgent.ts";
import type { AuthorizedAgent } from "../api/types/AuthorizedAgent.ts";
import type { Grant } from "../api/types/Grant.ts";
import type { User } from "../api/types/User.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { Button, ErrorNote, LoadFailure, Loading, Select, usePageTitle } from "../ui/controls.tsx";
import { Loaded, ProfileFields } from "./ApiAccess.tsx";
import { CreateCode } from "./CreateCode.tsx";
import { Entrance } from "./Entrance.tsx";
import { Modules, type ScreenModule, useModules } from "./module.ts";
import { ProviderButtons } from "./oidc.tsx";
import { accessQuery, profileQuery, signInPageQuery, useRefresh } from "./queries.ts";
import { summaryOf, useRights } from "./roles.ts";
import { AnySignIn } from "./SignIn.tsx";
import { SignOutButton } from "./SignOutButton.tsx";
import { CurrentTenant, useTenant } from "./tenant.ts";

/** What the agent wrote in the address. */
const requestOf = (params: URLSearchParams): AgentRequest => ({
  response_type: params.get("response_type"),
  client_id: params.get("client_id"),
  redirect_uri: params.get("redirect_uri"),
  state: params.get("state"),
  code_challenge: params.get("code_challenge"),
  code_challenge_method: params.get("code_challenge_method"),
  resource: params.get("resource"),
});

/** The agent, and what it asks. */
interface Asked {
  agent: AskingAgent;
  request: AgentRequest;
}

const leaveFor = (address: string) => window.location.assign(address);

export function AuthorizeAgent({ modules }: { modules: ScreenModule[] }) {
  usePageTitle(t.agents.title);
  const token = useToken();
  const [params] = useSearchParams();
  const body = requestOf(params);
  const agent = useQuery({
    queryKey: ["agent-request", body],
    queryFn: () => request<AskingAgent>("POST", "/auth/agents/preview", { body }),
    staleTime: Infinity,
  });
  // Before anything else: nobody signs in for a request that leads nowhere.
  if (!agent.data) {
    if (!agent.error) return null;
    const isWrong = isRefused(agent.error, "invalid_agent_request");
    return (
      <Entrance title={t.agents.title} intro={t.core.tagline}>
        {isWrong ? (
          <ErrorNote error={agent.error} />
        ) : (
          <LoadFailure error={agent.error} retry={() => void agent.refetch()} />
        )}
      </Entrance>
    );
  }
  if (!token) return <AnySignIn />;
  return <Choice asked={{ agent: agent.data, request: body }} modules={modules} />;
}

function Choice({ asked, modules }: { asked: Asked; modules: ScreenModule[] }) {
  const { agent } = asked;
  const texts = t.agents;
  const profile = useQuery(profileQuery);
  const tenants = useQuery({
    queryKey: ["agent-tenants"],
    queryFn: () => request<AgentTenant[]>("GET", "/auth/agents/tenants"),
  });
  const [chosen, setChosen] = useState("");
  const user = profile.data?.user;
  if (!user || !tenants.data) {
    const failed = [profile, tenants].filter(({ error }) => error);
    if (!failed.length) return null;
    return (
      <Entrance title={texts.asksAny(agent.name)} intro={texts.intro}>
        <LoadFailure
          error={failed[0]!.error}
          retry={() => {
            for (const query of failed) void query.refetch();
          }}
        />
      </Entrance>
    );
  }
  const all = tenants.data;
  const allowed = all.filter((one) => one.allowed);
  const tenant = allowed.find(({ id }) => id === chosen) ?? (allowed.length === 1 ? allowed[0] : undefined);
  const copied = (id: string) => allowed.some(({ production }) => production?.id === id);
  const labelOf = ({ id, name, production }: AgentTenant) =>
    production
      ? texts.copyOf(name, production.name)
      : copied(id)
        ? texts.production(name)
        : name;
  const refuse = (label: string) => <Button onClick={() => leaveFor(agent.refusal)}>{label}</Button>;
  return (
    <Entrance
      title={tenant ? texts.asks(agent.name, tenant.name) : texts.asksAny(agent.name)}
      intro={texts.intro}
    >
      <div className="stack tight">
        <p>
          {texts.you(user.name)} <SignOutButton label={texts.notYou} />
        </p>
        <p>
          {texts.returnsTo} <strong>{agent.returns_to}</strong>.{" "}
          <span className="muted">{texts.ownName(agent.name)}</span>
        </p>
        {allowed.length === 0 ? (
          <>
            <p role="alert" className="banner alert">
              {all.length === 1 ? texts.notAllowed(all[0]!.name) : texts.notAllowedAnywhere}
            </p>
            <div className="row">{refuse(texts.goBack(agent.name))}</div>
          </>
        ) : (
          <>
            <Select
              label={texts.tenant}
              value={tenant?.id ?? ""}
              onChange={setChosen}
              options={[
                ...(tenant ? [] : [{ value: "", label: texts.choose }]),
                ...allowed.map((one) => ({ value: one.id, label: labelOf(one) })),
              ]}
            />
            {tenant ? (
              <Inside key={tenant.id} tenant={tenant} user={user} modules={modules}>
                <Access asked={asked} refusal={refuse(texts.refuse)} />
              </Inside>
            ) : (
              <div className="row">{refuse(texts.refuse)}</div>
            )}
          </>
        )}
      </div>
    </Entrance>
  );
}

/** Enters the tenant, as its own pages do. What is missing to enter is asked here. */
function Inside({
  tenant: { id, slug, production },
  user,
  modules,
  children,
}: {
  tenant: AgentTenant;
  user: User;
  modules: ScreenModule[];
  children: ReactNode;
}) {
  const access = useQuery(accessQuery(id));
  // Stays until the person has kept their backup codes: the company opens before that.
  const [creating, setCreating] = useState(false);
  const needsCode = isRefused(access.error, "code_required");
  if (needsCode && !creating) setCreating(true);
  if (creating) {
    const enter = async () => {
      await access.refetch();
      setCreating(false);
    };
    return (
      <>
        <p>{t.reasons.code_required}</p>
        <CreateCode onDone={() => void enter()} />
      </>
    );
  }
  if (!access.data) {
    if (!access.error) return <Loading />;
    const reason = access.error instanceof ApiError ? access.error.reason : null;
    if (reason?.reason === "provider_required") {
      return (
        <>
          <ErrorNote error={access.error} />
          <ProviderOf slug={slug} />
        </>
      );
    }
    return <LoadFailure error={access.error} retry={() => void access.refetch()} />;
  }
  return (
    <CurrentTenant value={{ user, tenant: access.data, production, base: `/${slug}` }}>
      <Named modules={modules}>{children}</Named>
    </CurrentTenant>
  );
}

/** The person comes back here once they signed in with it. */
function ProviderOf({ slug }: { slug: string }) {
  const { data: page } = useQuery(signInPageQuery(slug));
  return page ? <ProviderButtons page={page} verb={t.core.continueWith} /> : null;
}

/** With the names of what the rights are about, even those that the company made. */
function Named({ modules, children }: { modules: ScreenModule[]; children: ReactNode }) {
  const known = useModules(modules);
  if (known.some(({ waiting }) => waiting)) return <Loading />;
  return <Modules value={known}>{children}</Modules>;
}

const NEW = "new";

function Access({ asked, refusal }: { asked: Asked; refusal: ReactNode }) {
  return (
    <Loaded>
      {({ profiles, available, grants }) => (
        <ProfileChoice
          asked={asked}
          refusal={refusal}
          profiles={profiles}
          available={available}
          grants={grants}
        />
      )}
    </Loaded>
  );
}

function ProfileChoice({
  asked,
  refusal,
  profiles,
  available,
  grants,
}: {
  asked: Asked;
  refusal: ReactNode;
  profiles: AccessProfile[];
  available: string[];
  grants: Grant[];
}) {
  const texts = t.agents;
  const { api } = useTenant();
  const refresh = useRefresh();
  const rights = useRights(grants);
  const [chosen, setChosen] = useState(() =>
    profiles.length === 0 ? NEW : profiles.length === 1 ? profiles[0]!.id : "",
  );
  // It is easier to take away than to add.
  const [draft, setDraft] = useState<AccessProfileInput>({ name: "", permissions: available });
  const isNew = chosen === NEW;
  const profile = profiles.find(({ id }) => id === chosen);
  const authorize = useAction({
    mutationFn: async () => {
      let id = chosen;
      if (isNew) {
        const made = await api<AccessProfile>("POST", "/access-profiles", draft);
        // It stays, even if what follows fails: trying again takes this one.
        await refresh();
        id = made.id;
        setChosen(id);
      }
      const body: AgentAuthorization = { request: asked.request, access_profile_id: id };
      return api<AuthorizedAgent>("POST", "/agents/authorize", body);
    },
    onSuccess: ({ address }) => leaveFor(address),
  });
  return (
    <form
      className="stack tight"
      onSubmit={(event) => {
        event.preventDefault();
        if (!authorize.isPending && (isNew || profile)) authorize.mutate();
      }}
    >
      <Select
        label={t.access.profile}
        value={isNew || profile ? chosen : ""}
        onChange={(value) => {
          authorize.reset();
          setChosen(value);
        }}
        options={[
          ...(isNew || profile ? [] : [{ value: "", label: texts.choose }]),
          ...profiles.map(({ id, name }) => ({ value: id, label: name })),
          { value: NEW, label: texts.newProfile },
        ]}
      />
      {isNew && (
        <>
          <ProfileFields
            available={available}
            grants={grants}
            draft={draft}
            onChange={setDraft}
            error={authorize.error}
          />
          <p className="muted">{texts.kept}</p>
        </>
      )}
      {profile && (
        <p className="banner plain">
          <strong>{texts.can(asked.agent.name)}</strong>{" "}
          {summaryOf(
            { permissions: profile.permissions.filter((one) => available.includes(one)), scopes: {} },
            rights,
          )}{" "}
          {texts.sight}
        </p>
      )}
      {!isNew && <ErrorNote error={authorize.error} />}
      <div className="row">
        {(isNew || profile) && (
          <Button type="submit" primary busy={authorize.isPending}>
            {isNew ? texts.saveAndAllow : texts.allow}
          </Button>
        )}
        {refusal}
      </div>
    </form>
  );
}
