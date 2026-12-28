import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { Link } from "react-router";
import { request } from "../api/client.ts";
import { useToken } from "../api/session.ts";
import type { Profile } from "../api/types/Profile.ts";
import type { SiteInput } from "../api/types/SiteInput.ts";
import type { SiteSettings } from "../api/types/SiteSettings.ts";
import { useAction } from "../api/useAction.ts";
import {
  Button,
  ErrorNote,
  LoadFailure,
  Loading,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../ui/controls.tsx";
import { Icon } from "../ui/Icon.tsx";
import { Avatar, IconTile } from "../ui/tiles.tsx";
import { Countries } from "./Countries.tsx";
import { Entrance } from "./Entrance.tsx";
import { profileQuery } from "./queries.ts";
import { ReservedNames, withTyped } from "./ReservedNames.tsx";
import { Leave } from "./relay.tsx";
import { AnySignIn } from "./SignIn.tsx";
import { SignOutButton } from "./SignOutButton.tsx";
import { usePlace } from "./site.ts";
import { t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";

type Page = "site" | "countries";

/** What concerns the whole CRM. Only at the general address, which always works. */
export function Administration({ page }: { page: Page }) {
  return useToken() ? <SignedIn page={page} /> : <AnySignIn />;
}

export function ToAdministration({ page }: { page: string }) {
  const { site } = usePlace();
  return site.general && <Leave origin={site.general} page={`/administration${page}`} />;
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
  return profile.data.can_create_tenants ? <Shell profile={profile.data} page={page} /> : <Refused />;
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
  const here = (other: Page) => (page === other ? "page" : undefined);
  return (
    <div className="shell">
      <nav aria-label={t.core.administration}>
        <div className="tenant">
          <span className="tile round small ink">
            <Icon name="gear" />
          </span>
          <span className="grow">{t.core.administration}</span>
        </div>
        <div className="menu">
          <Link to="/administration" aria-current={here("site")}>
            <IconTile icon="globe" color="teal" />
            {t.core.siteAddress}
          </Link>
          <Link to="/administration/pays" aria-current={here("countries")}>
            <IconTile icon="pin" color="pink" />
            {t.core.countries}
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
            <SignOutButton />
          </span>
        </div>
      </nav>
      <main>{page === "site" ? <SiteAddress /> : <Countries />}</main>
    </div>
  );
}

function SiteAddress() {
  usePageTitle(t.core.siteAddress);
  const settings = useQuery({
    queryKey: ["site-settings"],
    queryFn: () => request<SiteSettings>("GET", "/auth/site/settings"),
    // Typing would be lost.
    refetchOnWindowFocus: false,
  });
  return (
    <div className="stack">
      <div className="page-title">
        <IconTile icon="globe" color="teal" size="large" />
        <h1>{t.core.siteAddress}</h1>
      </div>
      {settings.data ? (
        <SiteForm saved={settings.data} />
      ) : settings.error ? (
        <LoadFailure error={settings.error} retry={() => void settings.refetch()} />
      ) : (
        <Loading />
      )}
    </div>
  );
}

function SiteForm({ saved }: { saved: SiteSettings }) {
  const queryClient = useQueryClient();
  const { site, update } = usePlace();
  const savedHost = saved.host ?? "";
  const [host, setHost] = useState(savedHost);
  const [names, setNames] = useState(saved.reserved_names);
  // Not added to the list yet. Saving adds it.
  const [typed, setTyped] = useState("");
  const wanted = withTyped(names, typed);
  const changed = host !== savedHost || wanted.join() !== saved.reserved_names.join();
  const { dialog } = useUnsavedChanges(changed);
  const save = useAction({
    mutationFn: (body: SiteInput) =>
      request<SiteSettings>("PUT", "/auth/site/settings", { body }),
    onSuccess: (kept) => {
      queryClient.setQueryData(["site-settings"], kept);
      setHost(kept.host ?? "");
      setNames(kept.reserved_names);
      setTyped("");
      update(kept.host);
    },
  });
  const problems = {
    host: problemOf(save.error, "host"),
    names: problemOf(save.error, "reserved_names"),
  };
  const example = host.trim().toLowerCase();
  const general = site.general ?? window.location.origin;
  return (
    <form
      className="card stack form"
      onSubmit={(event) => {
        event.preventDefault();
        if (changed && !save.isPending) {
          setNames(wanted);
          setTyped("");
          save.mutate({ host, reserved_names: wanted });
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
          example ? t.core.hostHelp(example) : t.core.noHostHelp(general)
        }
      />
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
        <Button type="submit" primary busy={save.isPending} idle={!changed}>
          {t.common.save}
        </Button>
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
