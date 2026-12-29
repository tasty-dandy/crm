import { t } from "../i18n/index.ts";
import { LockNote, usePageTitle } from "../ui/controls.tsx";
import { IconTile } from "../ui/tiles.tsx";
import type { MenuItem, ScreenModule } from "./module.ts";
import { SettingsLockNote } from "./SettingsLock.tsx";
import { isAllowed, useTenant } from "./tenant.ts";

export const objectsMenu = (): MenuItem => ({
  path: "objets",
  label: t.core.objects,
  icon: "tree",
  color: "orange",
});

/** The lists and trees that the records use, under the type of record they are for. */
export function Objects({ modules }: { modules: ScreenModule[] }) {
  usePageTitle(t.core.objects);
  const { tenant } = useTenant();
  const { icon, color } = objectsMenu();
  return (
    <div className="stack">
      {!tenant.is_admin && (
        <LockNote title={t.common.readOnly}>{t.core.settingsLocked(tenant.name)}</LockNote>
      )}
      {tenant.is_admin && <SettingsLockNote />}
      <div>
        <div className="page-title">
          <IconTile icon={icon} color={color} size="large" />
          <h1>{t.core.objects}</h1>
        </div>
        <p className="muted intro">{t.core.objectsHelp(tenant.name)}</p>
      </div>
      {modules.map(({ menu, lists: Lists }) => {
        const [item] = menu();
        if (!Lists || !item) return null;
        if (item.permission && !isAllowed(tenant, item.permission)) return null;
        return (
          <div key={item.path} className="stack">
            <div className="row">
              <IconTile icon={item.icon} color={item.color} />
              <h2>{item.label}</h2>
            </div>
            <Lists />
          </div>
        );
      })}
    </div>
  );
}
