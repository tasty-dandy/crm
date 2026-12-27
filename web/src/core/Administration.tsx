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
  problemOf,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../ui/controls.tsx";
import { Icon } from "../ui/Icon.tsx";
import { Avatar, IconTile } from "../ui/tiles.tsx";
import { Entrance } from "./Entrance.tsx";
import { profileQuery } from "./queries.ts";
import { Leave } from "./relay.tsx";
import { AnySignIn } from "./SignIn.tsx";
import { SignOutButton } from "./SignOutButton.tsx";
import { usePlace } from "./site.ts";

/** What concerns the whole CRM. Only at the general address, which always works. */
export function Administration() {
  return useToken() ? <SignedIn /> : <AnySignIn />;
}

export function ToAdministration() {
  const { site } = usePlace();
  return site.general && <Leave origin={site.general} page="/administration" />;
}

function SignedIn() {
  const profile = useQuery(profileQuery);
  if (profile.error && !profile.data) {
    return (
      <Entrance title="Administration" intro="Les réglages communs à toutes les entreprises.">
        <LoadFailure error={profile.error} retry={() => void profile.refetch()} />
      </Entrance>
    );
  }
  if (!profile.data) return null;
  return profile.data.can_create_tenants ? <Shell profile={profile.data} /> : <Refused />;
}

function Refused() {
  usePageTitle("Accès impossible");
  return (
    <Entrance title="Accès impossible" intro="Cette page est réservée à l'administrateur du CRM.">
      <div className="row apart">
        <Link to="/?choix">Voir mes entreprises</Link>
        <SignOutButton label="Se connecter autrement" />
      </div>
    </Entrance>
  );
}

function Shell({ profile: { user } }: { profile: Profile }) {
  usePageTitle("Adresse du site");
  const settings = useQuery({
    queryKey: ["site-settings"],
    queryFn: () => request<SiteSettings>("GET", "/auth/site/settings"),
    // Typing would be lost.
    refetchOnWindowFocus: false,
  });
  return (
    <div className="shell">
      <nav aria-label="Administration">
        <div className="tenant">
          <span className="tile round small ink">
            <Icon name="gear" />
          </span>
          <span className="grow">Administration</span>
        </div>
        <div className="menu">
          <Link to="/administration" aria-current="page">
            <IconTile icon="globe" color="teal" />
            Adresse du site
          </Link>
        </div>
        <Link className="back" to="/?choix">
          <Icon name="left" />
          Mes entreprises
        </Link>
        <div className="person">
          <Avatar name={user.name} size="medium" />
          <span className="lines">
            <strong>{user.name}</strong>
            <SignOutButton />
          </span>
        </div>
      </nav>
      <main>
        <div className="stack">
          <div className="page-title">
            <IconTile icon="globe" color="teal" size="large" />
            <h1>Adresse du site</h1>
          </div>
          {settings.data ? (
            <SiteForm saved={settings.data} />
          ) : settings.error ? (
            <LoadFailure error={settings.error} retry={() => void settings.refetch()} />
          ) : (
            <Loading />
          )}
        </div>
      </main>
    </div>
  );
}

function SiteForm({ saved }: { saved: SiteSettings }) {
  const queryClient = useQueryClient();
  const { site, update } = usePlace();
  const savedHost = saved.host ?? "";
  const savedNames = saved.reserved_names.join(", ");
  const [host, setHost] = useState(savedHost);
  const [names, setNames] = useState(savedNames);
  const changed = host !== savedHost || names !== savedNames;
  const { dialog } = useUnsavedChanges(changed);
  const save = useAction({
    mutationFn: (body: SiteInput) =>
      request<SiteSettings>("PUT", "/auth/site/settings", { body }),
    onSuccess: (kept) => {
      queryClient.setQueryData(["site-settings"], kept);
      setHost(kept.host ?? "");
      setNames(kept.reserved_names.join(", "));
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
        if (changed && !save.isPending) save.mutate({ host, reserved_names: names.split(",") });
      }}
    >
      {dialog}
      <TextInput
        label="Host"
        placeholder="yoops.org"
        autoCapitalize="none"
        spellCheck={false}
        value={host}
        onChange={setHost}
        error={problems.host}
        help={
          example
            ? `Commun à toutes les entreprises. Chacune a son adresse devant : norelia.${example}, atelier-brun.${example}.`
            : `Commun à toutes les entreprises. Sans host, leur adresse est ${general}/norelia.`
        }
      />
      <TextInput
        label="Noms déjà utilisés par d'autres sites"
        optional
        autoCapitalize="none"
        spellCheck={false}
        value={names}
        onChange={setNames}
        error={problems.names}
        help="Séparés par des virgules. Aucune entreprise ne pourra les prendre."
      />
      {!problems.host && !problems.names && <ErrorNote error={save.error} />}
      {save.isSuccess && !changed && (
        <output className="banner good">Réglages enregistrés.</output>
      )}
      <div className="row">
        <Button type="submit" primary busy={save.isPending} idle={!changed}>
          Enregistrer
        </Button>
        <Button
          idle={!changed}
          onClick={() => {
            setHost(savedHost);
            setNames(savedNames);
            save.reset();
          }}
        >
          Annuler
        </Button>
      </div>
    </form>
  );
}
