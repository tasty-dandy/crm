import { useId } from "react";
import { request } from "../api/client.ts";
import type { Culture } from "../api/types/Culture.ts";
import type { CultureChoice } from "../api/types/CultureChoice.ts";
import type { TenantAccess } from "../api/types/TenantAccess.ts";
import { useAction } from "../api/useAction.ts";
import { culture, t } from "../i18n/index.ts";
import { cultureName } from "../i18n/words.ts";
import { ErrorNote } from "../ui/controls.tsx";
import { useTenant } from "./tenant.ts";

/** The language of the person here, among those the tenant opened. */
export function LanguageChoice() {
  const { tenant } = useTenant();
  const id = useId();
  const choose = useAction({
    mutationFn: (chosen: Culture) => {
      const body: CultureChoice = { tenant_id: tenant.id, culture: chosen };
      return request<TenantAccess>("PUT", "/auth/culture", { body });
    },
    // The browser warns if something being typed would be lost.
    onSuccess: () => window.location.reload(),
  });
  if (tenant.cultures.length < 2) return null;
  return (
    <div className="language">
      <label htmlFor={id}>{t.core.language}</label>
      <select
        id={id}
        value={culture}
        disabled={choose.isPending}
        onChange={(event) => choose.mutate(event.target.value as Culture)}
      >
        {tenant.cultures.map((open) => (
          <option key={open} value={open}>
            {cultureName(open)}
          </option>
        ))}
      </select>
      <ErrorNote error={choose.error} />
    </div>
  );
}
