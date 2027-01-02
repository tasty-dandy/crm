import { useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { CULTURES } from "../api/types/catalogue.ts";
import type { Culture } from "../api/types/Culture.ts";
import type { TenantCultures } from "../api/types/TenantCultures.ts";
import { useAction } from "../api/useAction.ts";
import * as i18n from "../i18n/index.ts";
import { t } from "../i18n/index.ts";
import { cultureName } from "../i18n/words.ts";
import { Button, Checkbox, ErrorNote, SaveButton, Select } from "../ui/controls.tsx";
import { useTyping } from "../ui/typing.ts";
import { cultureIn } from "./culture.ts";
import { accessQuery } from "./queries.ts";
import { useSettingsLock } from "./SettingsLock.tsx";
import { useTenant } from "./tenant.ts";

/** The languages of the tenant: those its members can choose, and its own one. */
export function LanguageSettings({
  onChanged,
  reload,
}: {
  onChanged: (changed: boolean) => void;
  /** Once saved, when this page must change of language. */
  reload: () => void;
}) {
  const { tenant, api } = useTenant();
  const queryClient = useQueryClient();
  const [cultures, setCultures] = useState(tenant.cultures);
  const [reference, setReference] = useState(tenant.culture);
  const settingsLocked = useSettingsLock();
  const locked = !tenant.is_admin || settingsLocked;
  const changed =
    reference !== tenant.culture ||
    cultures.length !== tenant.cultures.length ||
    cultures.some((culture) => !tenant.cultures.includes(culture));
  useEffect(() => onChanged(changed), [changed, onChanged]);
  const opened = useTyping(cultures, setCultures);
  const chosen = useTyping(reference, setReference);
  const save = useAction({
    mutationFn: (body: TenantCultures) => {
      opened.sends(cultures);
      chosen.sends(reference);
      return api<TenantCultures>("PUT", "/tenant/cultures", body);
    },
    onSuccess: (kept) => {
      opened.keeps(kept.cultures);
      chosen.keeps(kept.culture);
      queryClient.setQueryData(
        accessQuery(tenant.id).queryKey,
        (access) => access && { ...access, ...kept },
      );
      // The country of reference may follow the language, and its currency is then proposed.
      void queryClient.invalidateQueries({ queryKey: [tenant.id, "currencies"] });
      const shown = cultureIn({ ...tenant, ...kept }, navigator.languages);
      if (shown !== i18n.culture || kept.culture !== i18n.reference) reload();
    },
  });
  const toggle = (culture: Culture, open: boolean) =>
    setCultures(CULTURES.filter((other) => (other === culture ? open : cultures.includes(other))));
  return (
    <form
      className="card stack form"
      aria-labelledby="languages"
      onSubmit={(event) => {
        event.preventDefault();
        if (changed && !locked && !save.isPending) save.mutate({ cultures, culture: reference });
      }}
    >
      <h2 id="languages">{t.core.languages}</h2>
      <p className="muted">{t.core.languagesHelp}</p>
      <fieldset>
        <legend>{t.core.openLanguages}</legend>
        <div className="languages">
          {CULTURES.map((culture) => (
            <Checkbox
              key={culture}
              label={
                <>
                  <span lang={culture}>{cultureName(culture)}</span>
                  {culture === reference && (
                    <span className="chip customer">{t.core.reference}</span>
                  )}
                </>
              }
              checked={cultures.includes(culture)}
              disabled={locked || culture === reference}
              onChange={(open) => toggle(culture, open)}
            />
          ))}
        </div>
      </fieldset>
      <Select
        label={t.core.referenceLanguage}
        help={t.core.referenceHelp}
        disabled={locked}
        value={reference}
        onChange={(culture) => setReference(culture as Culture)}
        options={cultures.map((culture) => ({ value: culture, label: cultureName(culture) }))}
      />
      <ErrorNote error={save.error} />
      {save.isSuccess && !changed && (
        <output className="banner good">{t.core.settingsSaved}</output>
      )}
      <div className="row">
        <SaveButton changed={changed} busy={save.isPending} locked={locked} />
        <Button
          idle={!changed}
          onClick={() => {
            setCultures(tenant.cultures);
            setReference(tenant.culture);
            save.reset();
          }}
        >
          {t.common.cancel}
        </Button>
      </div>
    </form>
  );
}
