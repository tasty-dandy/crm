import { useState } from "react";
import { Link, useLocation } from "react-router";
import type { NewVersion } from "../api/types/NewVersion.ts";
import type { TenantAccess } from "../api/types/TenantAccess.ts";
import { t } from "../i18n/index.ts";
import { messageOf } from "../i18n/messages.ts";
import { ownName } from "../i18n/names.ts";
import { Button, LockNote } from "../ui/controls.tsx";
import { SavePlace } from "../ui/Saving.tsx";
import { EndBatch, useOpenBatch } from "./Batch.tsx";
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
  const texts = t.environments;
  if (production) {
    return (
      <>
        {texts.lockedInCopy} {tenant.change_settings && <Start action={tenant.change_settings} />}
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

/** Starts changing them without leaving the page. */
function Start({ action }: { action: NonNullable<TenantAccess["change_settings"]> }) {
  const { path } = useTenant();
  const changes = useChangesPage();
  const open = useOpenBatch();
  const texts = t.environments;
  return (
    <>
      <button
        type="button"
        className="link"
        aria-disabled={open.isPending || undefined}
        onClick={() => {
          if (!open.isPending) open.mutate();
        }}
      >
        {ownName(action.names)}
      </button>
      {open.error && (
        <span role="alert">
          {" "}
          {messageOf(open.error)}{" "}
          {/* What stands in the way is told there, and what to do about it. */}
          {changes && <Link to={path(changes)}>{texts.ofCopy}</Link>}
        </span>
      )}
    </>
  );
}

/**
 * Told on every page of a copy: nobody takes it for the place where people work. Changing its
 * settings ends here, on the page where someone was.
 */
export function CopyBand() {
  const { tenant, production, path } = useTenant();
  const { pathname } = useLocation();
  const changes = useChangesPage();
  const [ending, setEnding] = useState(false);
  /** What came of it, told until the page changes. */
  const [ended, setEnded] = useState<{ made: NewVersion | null; on: string } | null>(null);
  const texts = t.environments;
  if (!production) return null;
  const changing = tenant.changing_settings;
  // The page of the changes has all of this.
  const acts = changes !== null && pathname !== path(changes);
  const told = !changing && acts && ended?.on === pathname ? ended : null;
  const number = told?.made?.number ?? null;
  return (
    <>
      <div className="banner copy">
        <span>
          <strong>{texts.copyBand(tenant.name, production.name)}</strong>{" "}
          {told ? (
            <output>
              {number === null ? texts.nothingChanged : texts.versionMade(number)}{" "}
              {texts.tryThemHelp}
            </output>
          ) : changing ? (
            texts.changingBand
          ) : (
            texts.copyBandHelp
          )}
        </span>
        {changing && acts && (
          <>
            <Link to={path(changes)}>{texts.seeChanges}</Link>
            <Button onClick={() => setEnding(true)}>{texts.doneChanging}</Button>
          </>
        )}
        {told && number !== null && <Link to={path(changes!)}>{texts.ofCopy}</Link>}
        <SavePlace />
      </div>
      {ending && changing && acts && (
        <EndBatch
          onEnd={(made) => {
            setEnded({ made, on: pathname });
            setEnding(false);
          }}
          onClose={() => setEnding(false)}
        />
      )}
    </>
  );
}
