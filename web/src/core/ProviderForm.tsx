import { useRef, useState } from "react";
import { Navigate, useLocation, useNavigate, useParams } from "react-router";
import type { NewOidcProvider } from "../api/types/NewOidcProvider.ts";
import type { OidcProvider } from "../api/types/OidcProvider.ts";
import type { OidcProviderUpdate } from "../api/types/OidcProviderUpdate.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { messageOf, problemOf } from "../i18n/messages.ts";
import {
  Button,
  Dialog,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  PasswordInput,
  Radios,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../ui/controls.tsx";
import { CopyField } from "../ui/CopyField.tsx";
import { useTest } from "./oidc.tsx";
import {
  domainsOf,
  failureIn,
  issuerOf,
  type Kind,
  KIND_NAMES,
  outcomeOf,
  PROVIDERS_PAGE,
  readIssuer,
  type TestOutcome,
} from "./providers.ts";
import { useNextProvider, useProviders, useRefresh } from "./queries.ts";
import { useTenant } from "./tenant.ts";

const CODE = { autoCapitalize: "none", autoComplete: "off", spellCheck: false };

export function NewProvider() {
  usePageTitle(t.providers.adding);
  const { tenant } = useTenant();
  return tenant.is_admin ? <Creation /> : null;
}

function Creation() {
  const texts = t.providers;
  const { api, path } = useTenant();
  const navigate = useNavigate();
  const refresh = useRefresh();
  const providers = useProviders();
  const next = useNextProvider();
  const test = useTest();
  const [kind, setKind] = useState<Kind>("microsoft");
  const [typed, setTyped] = useState({ name: "", issuer: "", clientId: "", secret: "", domains: "" });
  const toSave = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(Object.values(typed).some(Boolean), toSave);
  const usual = kind === "other" ? "" : KIND_NAMES[kind];
  // Two of the same kind must be told apart.
  const named =
    kind === "other" ||
    Boolean(providers.data?.some(({ name }) => name.toLowerCase() === usual.toLowerCase()));

  const save = useAction({
    mutationFn: (body: NewOidcProvider) => api<OidcProvider>("POST", "/oidc-providers", body),
    onSuccess: async (provider) => {
      unsaved.release();
      try {
        await test.mutateAsync(provider.id);
      } catch (error) {
        // Declared, but not tested: goes on from its own page.
        void refresh();
        void navigate(path(`${PROVIDERS_PAGE}/${provider.id}`), {
          replace: true,
          state: outcomeOf(error),
        });
      }
    },
  });
  const failed = next.error ?? providers.error;
  if (failed) {
    return (
      <LoadFailure
        error={failed}
        retry={() => {
          void next.refetch();
          void providers.refetch();
        }}
      />
    );
  }
  if (!next.data || !providers.data) return <Loading />;

  const input = (field: keyof typeof typed, sent: string) => ({
    value: typed[field],
    onChange: (value: string) => setTyped((typed) => ({ ...typed, [field]: value })),
    error: problemOf(save.error, sent),
  });
  const shown = ["name", "issuer", "client_id", "client_secret", "domains"];
  const inPlace = shown.some((field) => problemOf(save.error, field));
  const service = kind === "other" ? typed.name.trim() || texts.theService : usual;
  return (
    <section className="card stack edit">
      <h2>{texts.adding}</h2>
      <form
        ref={toSave}
        className="stack"
        onSubmit={(event) => {
          event.preventDefault();
          save.mutate({
            id: next.data.id,
            name: named ? typed.name : usual,
            issuer: issuerOf(kind, typed.issuer),
            client_id: typed.clientId,
            client_secret: typed.secret,
            domains: domainsOf(typed.domains),
          });
        }}
      >
        <Radios
          label={texts.kind}
          value={kind}
          onChange={(kind) => {
            setKind(kind);
            // An address is no directory, nor the other way round.
            setTyped((typed) => ({ ...typed, issuer: "" }));
            save.reset();
          }}
          options={[
            { value: "microsoft", label: KIND_NAMES.microsoft },
            { value: "google", label: KIND_NAMES.google },
            { value: "other", label: texts.otherKind },
          ]}
        />
        {named && (
          <TextInput
            label={texts.name}
            required
            autoComplete="off"
            placeholder={texts.nameExample}
            {...input("name", "name")}
          />
        )}
        <h3>{texts.step1(service)}</h3>
        <CopyField label={texts.returnAddress} value={next.data.redirect_url} />
        <h3>{texts.step2(service)}</h3>
        {kind === "other" && (
          <TextInput
            label={texts.issuer}
            help={texts.issuerHelp}
            required
            {...CODE}
            {...input("issuer", "issuer")}
          />
        )}
        <TextInput
          label={kind === "microsoft" ? texts.msClientId : texts.clientId}
          required
          {...CODE}
          {...input("clientId", "client_id")}
        />
        {kind === "microsoft" && (
          <TextInput label={texts.directory} required {...CODE} {...input("issuer", "issuer")} />
        )}
        <PasswordInput
          label={kind === "microsoft" ? texts.msSecret : texts.secret}
          help={texts.secretHelp}
          required
          autoComplete="new-password"
          {...input("secret", "client_secret")}
        />
        <TextInput
          label={texts.domains}
          optional
          help={texts.domainsHelp}
          placeholder={texts.domainsExample}
          {...CODE}
          {...input("domains", "domains")}
        />
        {!inPlace && <ErrorNote error={save.error} />}
        <p className="help">{texts.testHelp(service)}</p>
        <div className="row">
          <Button type="submit" primary busy={save.isPending || test.isPending}>
            {texts.saveAndTest}
          </Button>
          <LinkButton to={path(PROVIDERS_PAGE)}>{t.common.cancel}</LinkButton>
        </div>
      </form>
      {unsaved.dialog}
    </section>
  );
}

export function ProviderPage() {
  const id = useParams()["id"];
  const { tenant, path } = useTenant();
  const providers = useProviders();
  usePageTitle(t.providers.title);
  if (!tenant.is_admin) return null;
  if (providers.data) {
    const provider = providers.data.find((one) => one.id === id);
    if (!provider) return <Navigate to={path(PROVIDERS_PAGE)} replace />;
    return <Edition key={provider.id} provider={provider} />;
  }
  return providers.error ? (
    <LoadFailure error={providers.error} retry={() => void providers.refetch()} />
  ) : (
    <Loading />
  );
}

function Edition({ provider }: { provider: OidcProvider }) {
  const texts = t.providers;
  const { api, path } = useTenant();
  const refresh = useRefresh();
  const test = useTest();
  const outcome = useLocation().state as TestOutcome | null;
  const [initial] = useState({
    name: provider.name,
    clientId: provider.client_id,
    secret: "",
    domains: provider.domains.join(", "),
  });
  const [typed, setTyped] = useState(initial);
  const [removing, setRemoving] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(JSON.stringify(typed) !== JSON.stringify(initial), toSave);
  const back = () => unsaved.leave(path(PROVIDERS_PAGE), { replace: true });
  const { kind, typed: issuer } = readIssuer(provider.issuer);
  // What a test is about.
  const toTest =
    !provider.tested_at || typed.clientId !== initial.clientId || typed.secret !== "";

  const save = useAction({
    mutationFn: (body: OidcProviderUpdate) =>
      api<OidcProvider>("PUT", `/oidc-providers/${provider.id}`, body),
    onSuccess: async () => {
      unsaved.release();
      if (toTest) await test.mutateAsync(provider.id).catch(() => refresh());
      else await refresh();
    },
    onDone: () => {
      if (!toTest) back();
    },
  });
  // About what was tested, not about what was saved since.
  const failure = save.isIdle ? failureIn(outcome) : test.error;
  const problem = (field: string) => problemOf(save.error, field) ?? problemOf(failure, field);
  const input = (field: keyof typeof typed, sent: string) => ({
    value: typed[field],
    onChange: (value: string) => setTyped((typed) => ({ ...typed, [field]: value })),
    error: problem(sent),
  });
  const inPlace = (error: unknown) =>
    ["name", "client_id", "client_secret", "domains"].some((field) => problemOf(error, field));
  return (
    <section className="card stack edit">
      <h2>{t.common.editing(provider.name)}</h2>
      {failure && (
        <div role="alert" className="banner warm">
          <div className="lines">
            <strong>{texts.failed}</strong>
            {!inPlace(failure) && <span>{messageOf(failure)}</span>}
            {!provider.active && <span>{texts.nothingChanged}</span>}
          </div>
        </div>
      )}
      <form
        ref={toSave}
        className="stack"
        onSubmit={(event) => {
          event.preventDefault();
          save.mutate({
            name: typed.name,
            client_id: typed.clientId,
            client_secret: typed.secret || null,
            active: provider.active,
            domains: domainsOf(typed.domains),
          });
        }}
      >
        <TextInput label={texts.name} required autoComplete="off" {...input("name", "name")} />
        <CopyField label={texts.returnAddress} value={provider.redirect_url} />
        <TextInput
          label={kind === "microsoft" ? texts.msClientId : texts.clientId}
          required
          {...CODE}
          {...input("clientId", "client_id")}
        />
        {kind !== "google" && (
          <TextInput
            label={kind === "microsoft" ? texts.directory : texts.issuer}
            help={texts.fixed}
            readOnly
            value={issuer}
            onChange={() => {}}
          />
        )}
        <PasswordInput
          label={kind === "microsoft" ? texts.msSecret : texts.secret}
          help={texts.secretKept}
          autoComplete="new-password"
          {...input("secret", "client_secret")}
        />
        <TextInput
          label={texts.domains}
          optional
          help={texts.domainsHelp}
          placeholder={texts.domainsExample}
          {...CODE}
          {...input("domains", "domains")}
        />
        {!inPlace(save.error) && <ErrorNote error={save.error} />}
        {toTest && <p className="help">{texts.testHelp(provider.name)}</p>}
        <div className="row apart">
          <div className="row">
            <Button type="submit" primary busy={save.isPending || test.isPending}>
              {toTest ? texts.saveAndTest : t.common.save}
            </Button>
            <LinkButton to={path(PROVIDERS_PAGE)}>{t.common.cancel}</LinkButton>
          </div>
          {provider.active && (
            <Button writes onClick={() => setRemoving(true)}>
              {texts.askRemoval}
            </Button>
          )}
        </div>
      </form>
      {removing && (
        <Removal
          provider={provider}
          onClose={() => setRemoving(false)}
          onRemoved={unsaved.release}
          onDone={back}
        />
      )}
      {unsaved.dialog}
    </section>
  );
}

function Removal({
  provider: { id, name, client_id, people },
  onClose,
  onRemoved,
  onDone,
}: {
  provider: OidcProvider;
  onClose: () => void;
  onRemoved: () => void;
  onDone: () => void;
}) {
  const texts = t.providers;
  const { api } = useTenant();
  const refresh = useRefresh();
  const stuck = people.filter((person) => person.only_way);
  const remove = useAction({
    mutationFn: () => {
      const body: OidcProviderUpdate = {
        name,
        client_id,
        client_secret: null,
        active: false,
        domains: null,
      };
      return api<OidcProvider>("PUT", `/oidc-providers/${id}`, body);
    },
    onSuccess: () => {
      onRemoved();
      return refresh();
    },
    onError: refresh,
    onDone,
  });
  return (
    <Dialog title={texts.removing(name)} onClose={onClose}>
      <p>{people.length ? texts.entering(people.length, name) : texts.nobody}</p>
      {stuck.length > 0 && (
        <>
          <p>
            <strong>{texts.noWay(stuck.length)}</strong>
          </p>
          <ul className="stack tight">
            {stuck.map((person) => (
              <li key={person.id} className="lines">
                <strong>{person.name}</strong>
                <span className="muted">{person.email}</span>
              </li>
            ))}
          </ul>
        </>
      )}
      {people.length > 0 && stuck.length === 0 && <p>{texts.allFine}</p>}
      <p className="muted">{texts.comesBack}</p>
      <ErrorNote error={remove.error} />
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button primary busy={remove.isPending} onClick={() => remove.mutate()}>
          {texts.remove}
        </Button>
      </div>
    </Dialog>
  );
}
