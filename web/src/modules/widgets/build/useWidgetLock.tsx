import type { ReactNode } from "react";
import { SettingsLockText } from "../../../core/SettingsLock.tsx";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";

/**
 * Why the widgets can only be read, by this person or for now. `ofModule`: it is in a module that
 * the company made, which takes the right to make them.
 */
export function useWidgetLock(ofModule: boolean): ReactNode {
  const { tenant, can } = useTenant();
  if (ofModule && !can("schemas.create_modules")) {
    return (
      <>
        <strong>{t.common.readOnly}</strong> {t.common.askAccess(t.modules.toEdit, tenant.name)}
      </>
    );
  }
  if (!can("schemas.write")) {
    return (
      <>
        <strong>{t.common.readOnly}</strong> {t.common.askAccess(t.building.toEdit, tenant.name)}
      </>
    );
  }
  return tenant.settings_locked && <SettingsLockText />;
}
