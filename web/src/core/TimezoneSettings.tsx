import { useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import type { TenantTimezone } from "../api/types/TenantTimezone.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";
import { Button, ErrorNote, SaveButton, Select } from "../ui/controls.tsx";
import { accessQuery } from "./queries.ts";
import { useSettingsLock } from "./SettingsLock.tsx";
import { useTenant } from "./tenant.ts";
import { zoneOptions } from "./timezones.ts";

/** Where the company is: when something leaves « at 08:00 », it is 08:00 there. */
export function TimezoneSettings({ onChanged }: { onChanged: (changed: boolean) => void }) {
  const { tenant, api } = useTenant();
  const queryClient = useQueryClient();
  const [timezone, setTimezone] = useState(tenant.timezone);
  const settingsLocked = useSettingsLock();
  const locked = !tenant.is_admin || settingsLocked;
  const changed = timezone !== tenant.timezone;
  useEffect(() => onChanged(changed), [changed, onChanged]);
  const save = useAction({
    mutationFn: (body: TenantTimezone) => api<TenantTimezone>("PUT", "/tenant/timezone", body),
    onSuccess: (kept) => {
      queryClient.setQueryData(
        accessQuery(tenant.id).queryKey,
        (access) => access && { ...access, ...kept },
      );
    },
  });
  const problem = problemOf(save.error, "timezone");
  return (
    <form
      className="card stack form"
      aria-label={t.dates.timezone}
      onSubmit={(event) => {
        event.preventDefault();
        if (changed && !locked && !save.isPending) save.mutate({ timezone });
      }}
    >
      <Select
        label={t.dates.timezone}
        help={t.dates.zones.help}
        error={problem}
        disabled={locked}
        value={timezone}
        onChange={setTimezone}
        options={zoneOptions(tenant.timezone)}
      />
      {!problem && <ErrorNote error={save.error} />}
      {save.isSuccess && !changed && (
        <output className="banner good">{t.core.settingsSaved}</output>
      )}
      <div className="row">
        <SaveButton changed={changed} busy={save.isPending} locked={locked} />
        <Button
          idle={!changed}
          onClick={() => {
            setTimezone(tenant.timezone);
            save.reset();
          }}
        >
          {t.common.cancel}
        </Button>
      </div>
    </form>
  );
}
