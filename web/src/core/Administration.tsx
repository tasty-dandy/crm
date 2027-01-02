import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { Link, useLocation } from "react-router";
import { request } from "../api/client.ts";
import { useToken } from "../api/session.ts";
import type { Profile } from "../api/types/Profile.ts";
import type { SiteInput } from "../api/types/SiteInput.ts";
import type { SiteSettings } from "../api/types/SiteSettings.ts";
import { useAction } from "../api/useAction.ts";
import {
  Button,
  Checkbox,
  ErrorNote,
  LoadFailure,
  Loading,
  SaveButton,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../ui/controls.tsx";
import { Icon } from "../ui/Icon.tsx";
import { Avatar, IconTile } from "../ui/tiles.tsx";
import { useTyping } from "../ui/typing.ts";
import { Mailer } from "./Mailer.tsx";
import { NightlyBackups } from "./NightlyBackups.tsx";
import { MainMenu } from "./MainMenu.tsx";
import { Countries } from "./Countries.tsx";
import { CustomerPage } from "./CustomerPage.tsx";
import { Customers } from "./Customers.tsx";
import { CUSTOMERS_PAGE } from "./customers.ts";
import { Entrance } from "./Entrance.tsx";
import { LEGAL_PAGE } from "./legal.tsx";
import { LegalDraftPage } from "./LegalDraft.tsx";
import { LegalPublisherPage, LegalTexts, LegalVersions } from "./LegalTexts.tsx";
import { LostCodes } from "./LostCodes.tsx";
import { BackupCodeUsed, MySignInLink } from "./MySignIn.tsx";
import { profileQuery } from "./queries.ts";
import { Registries } from "./Registries.tsx";
import { REGISTRIES_PAGE } from "./registries.ts";
import { EditRegistry, NewRegistry } from "./RegistryForm.tsx";
import { RegistryPage } from "./RegistryPage.tsx";
import { ReservedNames, withTyped } from "./ReservedNames.tsx";
import { Leave } from "./relay.tsx";
import { AnySignIn } from "./SignIn.tsx";
import { EditServer, NewServer } from "./ServerForm.tsx";
import { ServerPage } from "./ServerPage.tsx";
import { Servers } from "./Servers.tsx";
import { SERVERS_PAGE } from "./servers.ts";
import { SignOutButton } from "./SignOutButton.tsx";
import { usePlace } from "./site.ts";
import { Translation } from "./Translation.tsx";
import { t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";

const PAGES = {
  customers: <Customers />,
  customer: <CustomerPage />,
  site: <SiteAddress />,
  countries: <Countries />,
  translation: <Translation />,
  mailer: <Mailer />,
  backups: <NightlyBackups />,
  lostCodes: <LostCodes />,
  legal: <LegalTexts />,
  legalPublisher: <LegalPublisherPage />,
  legalDraft: <LegalDraftPage />,
  legalVersions: <LegalVersions />,
  servers: <Servers />,
  newServer: <NewServer />,
  server: <ServerPage />,
  editServer: <EditServer />,
  registries: <Registries />,
  newRegistry: <NewRegistry />,
  registry: <RegistryPage />,
  editRegistry: <EditRegistry />,
};
type Page = keyof typeof PAGES;

/** Between two looks at a host being checked, then at one that is not ready. */
const SOON = 1_000;
const LATER = 15_000;

/** What concerns the whole CRM. Only at the general address, which always works. */
export function Administration({ page }: { page: Page }) {
  return useToken() ? <SignedIn page={page} /> : <AnySignIn />;
}

export function ToAdministration() {
  const { site } = usePlace();
  const { pathname } = useLocation();
  return site.general && <Leave origin={site.general} page={pathname} />;
}

function SignedIn({ page }: { page: Page }) {
  const profile = useQuery(profileQuery);
  if (profile.error && !profile.data) {
    return (
      <Entrance title={t.core.administration} intro={t.core.administrationIntro}>
        <LoadFailure error={profile.error} retry={() => void profile.refetch()} />
      </Entrance>
    );
  }
  if (!profile.data) return null;
  return profile.data.administers_crm ? <Shell profile={profile.data} page={page} /> : <Refused />;
}

function Refused() {
  usePageTitle(t.core.noAccess);
  return (
    <Entrance title={t.core.noAccess} intro={t.core.administrationRefused}>
      <div className="row apart">
        <Link to="/?choix">{t.core.seeMyTenants}</Link>
        <SignOutButton label={t.core.signInOtherwise} />
      </div>
    </Entrance>
  );
}

function Shell({ profile: { user }, page }: { profile: Profile; page: Page }) {
  const here = (...pages: Page[]) => (pages.includes(page) ? "page" : undefined);
  return (
    <div className="shell">
      <MainMenu label={t.core.administration}>
        <div className="tenant">
          <span className="tile round small ink">
            <Icon name="gear" />
          </span>
          <span className="grow">{t.core.administration}</span>
        </div>
        <div className="menu">
          <Link
            to={SERVERS_PAGE}
            aria-current={here("servers", "newServer", "server", "editServer")}
          >
            <IconTile icon="database" color="orange" />
            {t.servers.title}
          </Link>
          <Link
            to={REGISTRIES_PAGE}
            aria-current={here("registries", "newRegistry", "registry", "editRegistry")}
          >
            <IconTile icon="code" color="teal" />
            {t.registries.title}
          </Link>
          <Link to={CUSTOMERS_PAGE} aria-current={here("customers", "customer")}>
            <IconTile icon="building" color="purple" />
            {t.customers.title}
          </Link>
          <Link to="/administration" aria-current={here("site")}>
            <IconTile icon="globe" color="teal" />
            {t.core.siteAddress}
          </Link>
          <Link to="/administration/pays" aria-current={here("countries")}>
            <IconTile icon="pin" color="pink" />
            {t.core.countries}
          </Link>
          <Link to="/administration/traduction" aria-current={here("translation")}>
            <IconTile icon="pen" color="blue" />
            {t.translation.title}
          </Link>
          <Link to="/administration/e-mails" aria-current={here("mailer")}>
            <IconTile icon="mail" color="purple" />
            {t.emails.title}
          </Link>
          <Link to="/administration/sauvegardes" aria-current={here("backups")}>
            <IconTile icon="box" color="teal" />
            {t.backups.title}
          </Link>
          <Link to="/administration/codes-perdus" aria-current={here("lostCodes")}>
            <IconTile icon="key" color="orange" />
            {t.entrance.lostCodes}
          </Link>
          <Link
            to={LEGAL_PAGE}
            aria-current={here("legal", "legalPublisher", "legalDraft", "legalVersions")}
          >
            <IconTile icon="page" color="blue" />
            {t.legal.title}
          </Link>
        </div>
        <Link className="back" to="/?choix">
          <Icon name="left" />
          {t.core.myTenants}
        </Link>
        <div className="person">
          <Avatar name={user.name} size="medium" />
          <span className="lines">
            <strong>{user.name}</strong>
            <MySignInLink />
            <SignOutButton />
          </span>
        </div>
      </MainMenu>
      <main>
        <BackupCodeUsed />
        {PAGES[page]}
      </main>
    </div>
  );
}

function SiteAddress() {
  usePageTitle(t.core.siteAddress);
  const settings = useQuery({
    queryKey: ["site-settings"],
    queryFn: () => request<SiteSettings>("GET", "/auth/site/settings"),
    refetchOnWindowFocus: false,
    refetchInterval: ({ state: { data } }) =>
      data?.obstacle ? (data.obstacle === "checking" ? SOON : LATER) : false,
  });
  return (
    <div className="stack">
      <div className="page-title">
        <IconTile icon="globe" color="teal" size="large" />
        <h1>{t.core.siteAddress}</h1>
      </div>
      {settings.data ? (
        <>
          <SiteForm saved={settings.data} />
          <SignUps validated={settings.data.validate_emails} />
        </>
      ) : settings.error ? (
        <LoadFailure error={settings.error} retry={() => void settings.refetch()} />
      ) : (
        <Loading />
      )}
    </div>
  );
}

/** Nothing to change yet: nobody has to prove their address. */
function SignUps({ validated }: { validated: boolean }) {
  return (
    <section className="card stack form">
      <h2>{t.core.signUps}</h2>
      <Checkbox label={t.core.validateEmails} checked={validated} disabled onChange={() => {}} />
      <p className="muted">{t.core.validateEmailsLocked}</p>
    </section>
  );
}

function SiteForm({ saved }: { saved: SiteSettings }) {
  const queryClient = useQueryClient();
  const { site, update } = usePlace();
  const savedHost = saved.waiting_host ?? saved.host ?? "";
  const [host, setHost] = useState(savedHost);
  const [names, setNames] = useState(saved.reserved_names);
  // Not added to the list yet. Saving adds it.
  const [typed, setTyped] = useState("");
  const wanted = withTyped(names, typed);
  const wantedHost = host.trim().toLowerCase();
  const changed = wantedHost !== savedHost || wanted.join() !== saved.reserved_names.join();
  const toSave = useRef<HTMLFormElement>(null);
  const { dialog } = useUnsavedChanges(changed, toSave);
  // It may start being used at any time.
  const inUse = site.general ? saved.host : null;
  useEffect(() => {
    if (site.host !== inUse) update({ host: inUse });
  }, [site.host, inUse, update]);
  const hosts = useTyping(host, setHost);
  const reserved = useTyping(names, setNames);
  const save = useAction({
    mutationFn: (body: SiteInput) => {
      hosts.sends(host);
      reserved.sends(wanted);
      return request<SiteSettings>("PUT", "/auth/site/settings", { body });
    },
    onSuccess: (kept) => {
      queryClient.setQueryData(["site-settings"], kept);
      hosts.keeps(kept.waiting_host ?? kept.host ?? "");
      reserved.keeps(kept.reserved_names);
    },
  });
  const problems = {
    host: problemOf(save.error, "host"),
    names: problemOf(save.error, "reserved_names"),
  };
  const general = site.general ?? window.location.origin;
  return (
    <form
      ref={toSave}
      className="card stack form"
      onSubmit={(event) => {
        event.preventDefault();
        if (changed && !save.isPending) {
          setNames(wanted);
          setTyped("");
          save.mutate({ host: wantedHost, reserved_names: wanted });
        }
      }}
    >
      {dialog}
      <TextInput
        label={t.core.host}
        optional
        placeholder="yoops.org"
        autoCapitalize="none"
        spellCheck={false}
        value={host}
        onChange={setHost}
        error={problems.host}
        help={
          wantedHost ? t.core.hostHelp(wantedHost) : t.core.noHostHelp(general)
        }
      />
      {!changed && !problems.host && <HostState saved={saved} />}
      <ReservedNames
        names={names}
        typed={typed}
        onChange={(names, typed) => {
          setNames(names);
          setTyped(typed);
          // It was about the former list.
          if (problems.names) save.reset();
        }}
        error={problems.names}
      />
      {!problems.host && !problems.names && <ErrorNote error={save.error} />}
      {save.isSuccess && !changed && (
        <output className="banner good">{t.core.settingsSaved}</output>
      )}
      <div className="row">
        <SaveButton changed={changed} busy={save.isPending} />
        <Button
          idle={!changed}
          onClick={() => {
            setHost(savedHost);
            setNames(saved.reserved_names);
            setTyped("");
            save.reset();
          }}
        >
          {t.common.cancel}
        </Button>
      </div>
    </form>
  );
}

function HostState({ saved: { host, waiting_host, obstacle } }: { saved: SiteSettings }) {
  if (!waiting_host || !obstacle) {
    return host && <output className="banner good">{t.core.hostActive}</output>;
  }
  if (obstacle === "checking") {
    return (
      <output className="banner info">
        <span>{t.core.hostChecking(waiting_host)}</span>
        <span className="spinner" aria-hidden="true" />
      </output>
    );
  }
  return (
    <output className="banner warm">
      <span>
        <strong>{t.core.hostWaiting}</strong> {t.core.hostObstacles[obstacle](waiting_host)}{" "}
        {t.core.hostWaitingHelp}
      </span>
    </output>
  );
}
