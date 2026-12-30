import { Link } from "react-router";
import { t } from "../i18n/index.ts";
import { LockNote } from "../ui/controls.tsx";
import { CHANGES_PAGE, ENVIRONMENTS_PAGE, pageOf } from "./environments.ts";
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

/** Where the settings of this copy are changed, for those who may. */
function useChangesPage(): string | null {
  const { tenant, production } = useTenant();
  if (!production || !tenant.changes_settings) return null;
  return tenant.is_admin ? pageOf(tenant) : CHANGES_PAGE;
}

function WhereToChange() {
  const { tenant, path, production } = useTenant();
  const changes = useChangesPage();
  const page = changes ?? (!production && tenant.is_admin ? ENVIRONMENTS_PAGE : null);
  const texts = t.environments;
  return (
    <>
      {production ? texts.lockedInCopy : texts.lockedInProduction}{" "}
      {page && (
        <Link to={path(page)}>
          {production ? texts.changeSettings : texts.seeEnvironments}
        </Link>
      )}
    </>
  );
}

/** Told on every page of a copy: nobody takes it for the place where people work. */
export function CopyBand() {
  const { tenant, production, path } = useTenant();
  const changes = useChangesPage();
  const texts = t.environments;
  if (!production) return null;
  const changing = tenant.records_locked;
  return (
    <p className="banner copy">
      <span>
        <strong>{texts.copyBand(tenant.name, production.name)}</strong>{" "}
        {changing ? texts.changingBand : texts.copyBandHelp}
      </span>
      {changing && changes && <Link to={path(changes)}>{texts.seeChanges}</Link>}
    </p>
  );
}
