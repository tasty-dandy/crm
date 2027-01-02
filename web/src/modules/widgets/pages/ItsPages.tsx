import type { ArrangedScreen } from "../../../api/types/ArrangedScreen.ts";
import type { Structure } from "../../../api/types/Structure.ts";
import { useTenant } from "../../../core/tenant.ts";
import { culture, t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { Family } from "../../schemas/objects/Family.tsx";
import { arrangePath, pathToNewPage, pathToPage } from "../address.ts";
import { useOwnPages, useScreens } from "../arrange/queries.ts";
import { blockOf } from "../blocks.ts";
import { useModuleLock } from "../../schemas/objects/ModuleGrid.tsx";

/** In « Modules »: the pages of one of them. */
export function ItsPages({ structure, module }: { structure: Structure; module: string }) {
  const ofProgram = structure.blocks.some(({ key }) => key === module);
  return ofProgram ? (
    <SuppliedPages structure={structure} module={module} />
  ) : (
    <OwnPages structure={structure} module={module} />
  );
}

/** Those of a module that the tenant made: those of the records of its objects, then the others. */
function OwnPages({ structure, module }: { structure: Structure; module: string }) {
  const { tenant, can } = useTenant();
  const { data, error } = useOwnPages();
  const deletable = useModuleLock() === null;
  const screens = useScreens();
  const pages = (data ?? [])
    .filter((page) => page.module === module)
    .toSorted((a, b) => named(a.labels).localeCompare(named(b.labels), culture));
  // They are only there to be composed.
  const records = can("schemas.write") ? recordPages(screens.data, structure, module) : [];
  const creates = can("schemas.create_modules") && !tenant.settings_locked;
  return (
    <Family
      id="pages"
      title={t.pages.title}
      intro={t.pages.intro}
      usual
      error={error ?? screens.error}
      items={
        data &&
        screens.data && [
          ...records
            .map(({ key, names, layout }) => ({
              key,
              label: t.pages.ofRecord(named(names)),
              detail: layout === null ? undefined : t.arrange.arranged,
              to: arrangePath(key, null),
            }))
            .toSorted((a, b) => a.label.localeCompare(b.label, culture)),
          ...pages.map(({ id, key, labels, kind }) => ({
            key: id,
            label: named(labels),
            detail: kind === "title" ? t.pages.titleShort : undefined,
            to: pathToPage(module, key),
            deletable,
          })),
        ]
      }
      add={creates && { label: t.pages.add, to: pathToNewPage(module) }}
    />
  );
}

/** The pages of the records of a module. */
const recordPages = (
  screens: ArrangedScreen[] | undefined,
  structure: Structure,
  module: string,
) =>
  (screens ?? []).filter(
    ({ object, module: own }) =>
      own === null && object !== null && blockOf(structure, object) === module,
  );

/** Those that the CRM supplies: the pages of its records. Others are made in a module of the tenant. */
function SuppliedPages({ structure, module }: { structure: Structure; module: string }) {
  const { can } = useTenant();
  const { data, error } = useScreens();
  // They are only there to be composed.
  if (!can("schemas.write")) return null;
  const pages = recordPages(data, structure, module);
  return (
    <Family
      id="pages"
      title={t.pages.title}
      intro={t.pages.intro}
      usual
      error={error}
      items={
        data &&
        pages.map(({ key, names, layout }) => ({
          key,
          label: named(names),
          // Where someone changed something.
          detail: layout === null ? undefined : t.arrange.arranged,
          to: arrangePath(key, null),
        }))
      }
    />
  );
}
