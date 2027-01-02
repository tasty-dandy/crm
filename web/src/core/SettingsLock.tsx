import { useState } from "react";
import { Link, useLocation } from "react-router";
import { t } from "../i18n/index.ts";
import { textOf } from "../i18n/messages.ts";
import { ownName } from "../i18n/names.ts";
import type { Reason } from "../i18n/words.ts";
import { Button, LockNote } from "../ui/controls.tsx";
import { SavePlace } from "../ui/Saving.tsx";
import { SaveVersion } from "./Batch.tsx";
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
  const texts = t.environments;
  if (production) {
    const obstacle = tenant.copy?.obstacle as Reason | null | undefined;
    return (
      <>
        {(obstacle && textOf(obstacle)) ?? texts.pausedHelp}{" "}
        {/* The last version is taken there. */}
        {obstacle?.reason === "copy_behind" && tenant.is_admin && changes && (
          <Link to={path(changes)}>{texts.ofCopy}</Link>
        )}
      </>
    );
  }
  return (
    <>
      {texts.lockedInProduction}{" "}
      {tenant.is_admin && <Link to={path(ENVIRONMENTS_PAGE)}>{texts.seeEnvironments}</Link>}
    </>
  );
}

/**
 * Told on every page of a copy: nobody takes it for the place where people work. What changed
 * in its settings since its version is counted there, and becomes a version from any page.
 */
export function CopyBand() {
  const { tenant, production, path } = useTenant();
  const { pathname } = useLocation();
  const page = useChangesPage();
  const [saving, setSaving] = useState(false);
  /** The version just made, told until the page changes or something else does. */
  const [made, setMade] = useState<{ number: number; on: string } | null>(null);
  const texts = t.environments;
  const { copy } = tenant;
  if (!production) return null;
  // The page of the changes has all of this.
  const here = page !== null && pathname === path(page);
  const save = here ? null : copy?.save;
  const told = !here && copy?.changes === 0 && made?.on === pathname;
  return (
    <>
      <div className="banner copy">
        <span>
          <strong>{texts.copyBand(tenant.name)}</strong>
          {copy && ` · ${texts.changesSince(copy.changes, copy.version)}`}
          {told && <output> · {texts.versionMade(made.number)}</output>}
        </span>
        {save && page && (
          <>
            <Link className="button secondary" to={path(page)}>
              {texts.seeChanges}
            </Link>
            <Button primary onClick={() => setSaving(true)}>
              {ownName(save.names)}…
            </Button>
          </>
        )}
        <SavePlace />
      </div>
      {saving && (
        <SaveVersion
          onSave={(number) => {
            setMade(number === null ? null : { number, on: pathname });
            setSaving(false);
          }}
          onClose={() => setSaving(false)}
        />
      )}
    </>
  );
}
