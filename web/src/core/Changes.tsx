import { t } from "../i18n/index.ts";
import { usePageTitle } from "../ui/controls.tsx";
import { IconTile } from "../ui/tiles.tsx";
import { Batch } from "./Batch.tsx";
import { useTenant } from "./tenant.ts";
import { UnknownPage } from "./TenantShell.tsx";

/**
 * Changing the settings of a copy, for whoever may without being an administrator: these
 * have it in the page of the copy, with all the rest.
 */
export function ChangesPage() {
  const { tenant, production } = useTenant();
  const texts = t.environments;
  usePageTitle(texts.ofCopy);
  if (!production || !tenant.changes_settings) return <UnknownPage />;
  return (
    <div className="stack">
      <div className="page-title">
        <IconTile icon="gear" color="teal" size="large" />
        <h1>{texts.ofCopy}</h1>
      </div>
      <Batch />
      <p className="muted">{texts.thenAdministrator}</p>
    </div>
  );
}
