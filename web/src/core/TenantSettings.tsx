import { useQueryClient } from "@tanstack/react-query";
import { type RefObject, useEffect, useRef, useState } from "react";
import { useNavigate } from "react-router";
import type { TenantSettings as Settings } from "../api/types/TenantSettings.ts";
import { useAction } from "../api/useAction.ts";
import {
  Button,
  ErrorNote,
  Labeled,
  SaveButton,
  Select,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../ui/controls.tsx";
import { useTyping } from "../ui/typing.ts";
import { useCountries } from "./countries.ts";
import { countryOptions } from "./countryList.ts";
import { accessQuery, profileQuery } from "./queries.ts";
import { relayed } from "./relay.tsx";
import { aroundSlug, tenantOrigin, usePlace } from "./site.ts";
import { useTenant } from "./tenant.ts";
import { t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";
import { CellSizes } from "../modules/territories/CellSizes.tsx";
import { CurrencySettings } from "./CurrencySettings.tsx";
import { FailedReactions } from "./FailedReactions.tsx";
import { LanguageSettings } from "./LanguageSettings.tsx";
import { SettingsLockNote } from "./SettingsLock.tsx";
import { TenantAddress } from "./TenantAddress.tsx";
import { TimezoneSettings } from "./TimezoneSettings.tsx";

/** Name, address, country, currencies, time zone and languages of the tenant. */
export function TenantSettings() {
  usePageTitle(t.core.settings);
  const { tenant } = useTenant();
  const [nameChanged, setNameChanged] = useState(false);
  const [sizesChanged, setSizesChanged] = useState(false);
  const [timezoneChanged, setTimezoneChanged] = useState(false);
  const [languagesChanged, setLanguagesChanged] = useState(false);
  const form = useRef<HTMLFormElement>(null);
  const { dialog, release } = useUnsavedChanges(
    nameChanged || timezoneChanged || sizesChanged || languagesChanged,
    // Only one form can be saved on the way, and the languages may read the whole page again.
    timezoneChanged || sizesChanged || languagesChanged ? null : form,
  );
  return (
    <>
      {dialog}
      {tenant.is_admin && <FailedReactions />}
      <SettingsForm form={form} onChanged={setNameChanged} release={release} />
      {/* Both are kept in versions. */}
      {tenant.is_admin && <SettingsLockNote />}
      <CurrencySettings />
      <TimezoneSettings onChanged={setTimezoneChanged} />
      <CellSizes onChanged={setSizesChanged} />
      <LanguageSettings
        onChanged={setLanguagesChanged}
        reload={() => {
          // Otherwise the browser warns about the other forms.
          if (!nameChanged && !timezoneChanged && !sizesChanged) release();
          window.location.reload();
        }}
      />
    </>
  );
}

function SettingsForm({
  form,
  onChanged,
  release,
}: {
  form: RefObject<HTMLFormElement | null>;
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
  const [country, setCountry] = useState(tenant.country);
  const countries = countryOptions(useCountries().data ?? [], country);
  const { before, after } = aroundSlug(place.site);
  const moving = slug.trim().toLowerCase() !== tenant.slug;
  const changed = name !== tenant.name || slug !== tenant.slug || country !== tenant.country;
  useEffect(() => onChanged(changed), [changed, onChanged]);
  const locked = !tenant.is_admin;
  const names = useTyping(name, setName);
  const slugs = useTyping(slug, setSlug);
  const save = useAction({
    mutationFn: (body: Settings) => {
      names.sends(name);
      slugs.sends(slug);
      return api<Settings>("PUT", "/tenant", body);
    },
    onSuccess: async (saved) => {
      const kept = { name: saved.name, slug: saved.slug };
      names.keeps(kept.name);
      slugs.keeps(kept.slug);
      const origin = place.slug && tenantOrigin(place.site, kept.slug);
      if (origin && kept.slug !== tenant.slug) {
        release();
        window.location.replace(relayed(origin, "/reglages", place));
        return;
      }
      queryClient.setQueryData(
        accessQuery(tenant.id).queryKey,
        (access) => access && { ...access, ...kept, country: saved.country ?? access.country },
      );
      // Such as the presets that copy its country.
      void queryClient.invalidateQueries({ queryKey: [tenant.id] });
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
  const problems = {
    name: problemOf(save.error, "name"),
    slug: problemOf(save.error, "slug"),
    country: problemOf(save.error, "country"),
  };
  return (
    <form
      ref={form}
      className="card stack form"
      onSubmit={(event) => {
        event.preventDefault();
        if (!changed || locked || save.isPending) return;
        // Not chosen, it goes on following the reference language.
        save.mutate({ name, slug, country: country === tenant.country ? null : country });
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
      <Select
        label={t.core.referenceCountry}
        help={t.core.referenceCountryHelp}
        error={problems.country}
        disabled={locked}
        value={country}
        onChange={setCountry}
        options={countries}
      />
      {!problems.name && !problems.slug && !problems.country && <ErrorNote error={save.error} />}
      {save.isSuccess && !changed && (
        <output className="banner good">{t.core.settingsSaved}</output>
      )}
      <div className="row">
        <SaveButton changed={changed} busy={save.isPending} locked={locked} />
        <Button
          idle={!changed}
          onClick={() => {
            setName(tenant.name);
            setSlug(tenant.slug);
            setCountry(tenant.country);
            save.reset();
          }}
        >
          {t.common.cancel}
        </Button>
      </div>
    </form>
  );
}
