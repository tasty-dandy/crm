import { useTenant } from "../../core/tenant.ts";
import { culture, t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { Family } from "../schemas/objects/Family.tsx";
import { newPublicFormPath, publicFormPath } from "./address.ts";
import { usePublicForms } from "./queries.ts";
import { useModuleLock } from "../schemas/objects/ModuleGrid.tsx";

/** In « Modules »: the forms that one of them offers to anyone. */
export function ItsPublicForms({ module }: { module: string }) {
  const { tenant, can } = useTenant();
  const { data, error } = usePublicForms();
  const deletable = useModuleLock() === null;
  const texts = t.publicForms;
  const forms = (data ?? [])
    .filter((one) => one.module === module)
    .toSorted((a, b) => named(a.labels).localeCompare(named(b.labels), culture));
  return (
    <Family
      id="public-forms"
      title={texts.title}
      intro={texts.intro}
      error={error}
      items={
        data &&
        forms.map(({ id, labels, open }) => ({
          key: id,
          label: named(labels),
          to: publicFormPath(id),
          deletable,
          detail: open ? undefined : texts.states.closed,
        }))
      }
      add={
        can("schemas.create_modules") &&
        !tenant.settings_locked && { label: texts.create, to: newPublicFormPath(module) }
      }
    />
  );
}
