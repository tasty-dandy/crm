import { useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { useNavigate } from "react-router";
import type { TenantSettings as Settings } from "../api/types/TenantSettings.ts";
import { useAction } from "../api/useAction.ts";
import {
  Button,
  ErrorNote,
  Labeled,
  LockNote,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../ui/controls.tsx";
import { IconTile } from "../ui/tiles.tsx";
import type { ScreenModule } from "./module.ts";
import { accessQuery, profileQuery } from "./queries.ts";
import { relayed } from "./relay.tsx";
import { aroundSlug, tenantOrigin, usePlace } from "./site.ts";
import { useTenant } from "./tenant.ts";
import { t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";
import { FailedReactions } from "./FailedReactions.tsx";
import { LanguageSettings } from "./LanguageSettings.tsx";
import { TenantAddress } from "./TenantAddress.tsx";

/** Name, address and languages of the tenant, then what each module lets it choose. */
export function TenantSettings({ modules }: { modules: ScreenModule[] }) {
  usePageTitle(t.core.tenantSettings);
  const { tenant } = useTenant();
  const [nameChanged, setNameChanged] = useState(false);
  const [languagesChanged, setLanguagesChanged] = useState(false);
  const { dialog, release } = useUnsavedChanges(nameChanged || languagesChanged);
  return (
    <div className="stack">
      {dialog}
      {!tenant.is_admin && (
        <LockNote title={t.common.readOnly}>{t.core.settingsLocked(tenant.name)}</LockNote>
      )}
      <div className="page-title">
        <IconTile icon="gear" color="teal" size="large" />
        <h1>{t.core.tenantSettings}</h1>
      </div>
      {tenant.is_admin && <FailedReactions />}
      <SettingsForm onChanged={setNameChanged} release={release} />
      <LanguageSettings
        onChanged={setLanguagesChanged}
        reload={() => {
          // Otherwise the browser warns about the other form.
          if (!nameChanged) release();
          window.location.reload();
        }}
      />
      {modules.map(({ settings: Settings }, index) => Settings && <Settings key={index} />)}
    </div>
  );
}

function SettingsForm({
  onChanged,
  release,
}: {
  onChanged: (changed: boolean) => void;
  /** Leaves without a warning. */
  release: () => void;
}) {
  const { tenant, api } = useTenant();
  const place = usePlace();
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const [name, setName] = useState(tenant.name);
  const [slug, setSlug] = useState(tenant.slug);
  const { before, after } = aroundSlug(place.site);
  const moving = slug.trim().toLowerCase() !== tenant.slug;
  const changed = name !== tenant.name || slug !== tenant.slug;
  useEffect(() => onChanged(changed), [changed, onChanged]);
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
      queryClient.setQueryData(
        accessQuery(tenant.id).queryKey,
        (access) => access && { ...access, ...kept },
      );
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
      <TextInput
        label={t.common.name}
        autoComplete="organization"
        required
        readOnly={locked}
        value={name}
        onChange={setName}
        error={problems.name}
        help={t.core.nameHelp}
      />
      <Labeled
        label={t.core.address}
        error={problems.slug}
        help={t.core.addressHelp}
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
            {t.core.moving(
              <strong>
                {before}
                {tenant.slug}
                {after}
              </strong>,
            )}
          </span>
        </p>
      )}
      {!locked && <TenantAddress />}
      {!problems.name && !problems.slug && <ErrorNote error={save.error} />}
      {save.isSuccess && !changed && (
        <output className="banner good">{t.core.settingsSaved}</output>
      )}
      <div className="row">
        <Button type="submit" primary locked={locked} busy={save.isPending} idle={!changed}>
          {t.common.save}
        </Button>
        <Button
          idle={!changed}
          onClick={() => {
            setName(tenant.name);
            setSlug(tenant.slug);
            save.reset();
          }}
        >
          {t.common.cancel}
        </Button>
      </div>
    </form>
  );
}
