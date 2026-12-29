import { Link } from "react-router";
import { t } from "../i18n/index.ts";
import { LockNote } from "../ui/controls.tsx";
import { ENVIRONMENTS_PAGE, pageOf } from "./environments.ts";
import { useTenant } from "./tenant.ts";

/** Whether the settings kept in versions cannot be changed here, whatever the rights. */
export const useSettingsLock = () => useTenant().tenant.settings_locked;

/** Tells why, and where they can be. */
export function SettingsLockNote() {
  const { tenant } = useTenant();
  if (!tenant.settings_locked) return null;
  return (
    <LockNote title={`${t.environments.settingsLocked}.`}>
      <WhereToChange />
    </LockNote>
  );
}

/** The same, for a note that has its own look. */
export function SettingsLockText() {
  return (
    <>
      <strong>{t.environments.settingsLocked}.</strong> <WhereToChange />
    </>
  );
}

function WhereToChange() {
  const { tenant, path, production } = useTenant();
  const texts = t.environments;
  return (
    <>
      {production ? texts.lockedInCopy : texts.lockedInProduction}{" "}
      {tenant.is_admin && (
        <Link to={path(production ? pageOf(tenant) : ENVIRONMENTS_PAGE)}>
          {production ? texts.changeSettings : texts.seeEnvironments}
        </Link>
      )}
    </>
  );
}

/** Told on every page of a copy: nobody takes it for the place where people work. */
export function CopyBand() {
  const { tenant, production, path } = useTenant();
  const texts = t.environments;
  if (!production) return null;
  const changing = tenant.records_locked;
  return (
    <p className="banner copy">
      <span>
        <strong>{texts.copyBand(tenant.name, production.name)}</strong>{" "}
        {changing ? texts.changingBand : texts.copyBandHelp}
      </span>
      {changing && tenant.is_admin && (
        <Link to={path(pageOf(tenant))}>{texts.seeChanges}</Link>
      )}
    </p>
  );
}
