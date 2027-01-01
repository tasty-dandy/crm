import { useId } from "react";
import { SettingsLockText } from "../../core/SettingsLock.tsx";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { LinkButton } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { arrangePath } from "./address.ts";
import "./widgets.css";

/** Leads to where a screen is arranged. Not there for those who may not. */
export function CustomizeButton({
  screen,
  record,
  label = t.arrange.customize,
  primary = false,
}: {
  screen: string;
  record: string | null;
  label?: string;
  primary?: boolean;
}) {
  const { tenant, can, path } = useTenant();
  const why = useId();
  if (!can("schemas.write")) return null;
  const content = (
    <>
      <Icon name={primary ? "plus" : "pen"} /> {label}
    </>
  );
  if (!tenant.settings_locked) {
    return (
      <LinkButton primary={primary} to={path(arrangePath(screen, record))}>
        {content}
      </LinkButton>
    );
  }
  // The page has a note of its own about the records: this one goes with the button.
  return (
    <span className="lines customize-locked">
      <button type="button" className="button locked" aria-disabled="true" aria-describedby={why}>
        {content}
      </button>
      <small id={why} className="muted">
        <SettingsLockText />
      </small>
    </span>
  );
}
