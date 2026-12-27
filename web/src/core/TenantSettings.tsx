import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useNavigate } from "react-router";
import type { TenantSettings as Settings } from "../api/types/TenantSettings.ts";
import { useAction } from "../api/useAction.ts";
import {
  Button,
  ErrorNote,
  Labeled,
  LockNote,
  problemOf,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../ui/controls.tsx";
import { IconTile } from "../ui/tiles.tsx";
import type { ScreenModule } from "./module.ts";
import { profileQuery } from "./queries.ts";
import { relayed } from "./relay.tsx";
import { aroundSlug, tenantOrigin, usePlace } from "./site.ts";
import { useTenant } from "./tenant.ts";

/** Name and address of the tenant, then what each module lets it choose. */
export function TenantSettings({ modules }: { modules: ScreenModule[] }) {
  usePageTitle("Réglages de l'entreprise");
  const { tenant } = useTenant();
  return (
    <div className="stack">
      {!tenant.is_admin && (
        <LockNote title="Lecture seule.">
          Ces réglages sont réservés aux administrateurs de {tenant.name}.
        </LockNote>
      )}
      <div className="page-title">
        <IconTile icon="gear" color="teal" size="large" />
        <h1>Réglages de l'entreprise</h1>
      </div>
      <SettingsForm />
      {modules.map(({ settings: Settings }, index) => Settings && <Settings key={index} />)}
    </div>
  );
}

function SettingsForm() {
  const { tenant, api } = useTenant();
  const place = usePlace();
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const [name, setName] = useState(tenant.name);
  const [slug, setSlug] = useState(tenant.slug);
  const { before, after } = aroundSlug(place.site);
  const moving = slug.trim().toLowerCase() !== tenant.slug;
  const changed = name !== tenant.name || slug !== tenant.slug;
  const { dialog, release } = useUnsavedChanges(changed);
  const locked = !tenant.is_admin;
  const save = useAction({
    mutationFn: (body: Settings) => api<Settings>("PUT", "/tenant", body),
    onSuccess: async (kept) => {
      setName(kept.name);
      setSlug(kept.slug);
      const origin = place.slug && tenantOrigin(place.site, kept.slug);
      if (origin && kept.slug !== tenant.slug) {
        release();
        window.location.replace(relayed(origin, "/reglages", place));
        return;
      }
      queryClient.setQueryData(profileQuery.queryKey, (profile) =>
        profile && {
          ...profile,
          tenants: profile.tenants.map((other) =>
            other.id === tenant.id ? { ...other, ...kept } : other,
          ),
        },
      );
      if (kept.slug !== tenant.slug) {
        release();
        await navigate(`/${kept.slug}/reglages`, { replace: true });
      }
    },
  });
  const problems = { name: problemOf(save.error, "name"), slug: problemOf(save.error, "slug") };
  return (
    <form
      className="card stack form"
      onSubmit={(event) => {
        event.preventDefault();
        if (changed && !locked && !save.isPending) save.mutate({ name, slug });
      }}
    >
      {dialog}
      <TextInput
        label="Nom"
        autoComplete="organization"
        required
        readOnly={locked}
        value={name}
        onChange={setName}
        error={problems.name}
        help="Le changer ne modifie pas l'adresse."
      />
      <Labeled
        label="Adresse dans le CRM"
        error={problems.slug}
        help="Minuscules sans accent, chiffres et tirets."
      >
        {(attributes) => (
          <span className="with-action around">
            {before && <span>{before}</span>}
            <input
              {...attributes}
              required
              readOnly={locked}
              autoCapitalize="none"
              spellCheck={false}
              value={slug}
              onChange={(event) => setSlug(event.target.value)}
            />
            {after && <span>{after}</span>}
          </span>
        )}
      </Labeled>
      {moving && !problems.slug && (
        <p className="banner info">
          <span>
            L'ancienne adresse,{" "}
            <strong>
              {before}
              {tenant.slug}
              {after}
            </strong>
            , renverra vers la nouvelle. Les liens et favoris de vos collègues continueront de
            marcher.
          </span>
        </p>
      )}
      {!problems.name && !problems.slug && <ErrorNote error={save.error} />}
      {save.isSuccess && !changed && (
        <output className="banner good">Réglages enregistrés.</output>
      )}
      <div className="row">
        <Button type="submit" primary locked={locked} busy={save.isPending} idle={!changed}>
          Enregistrer
        </Button>
        <Button
          idle={!changed}
          onClick={() => {
            setName(tenant.name);
            setSlug(tenant.slug);
            save.reset();
          }}
        >
          Annuler
        </Button>
      </div>
    </form>
  );
}
