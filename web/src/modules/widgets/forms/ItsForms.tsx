import { useTenant } from "../../../core/tenant.ts";
import { culture, t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { Family } from "../../schemas/objects/Family.tsx";
import { formPath, newFormPath } from "./address.ts";
import { useForms } from "./queries.ts";
import { useModuleLock } from "../../schemas/objects/ModuleGrid.tsx";

/** In « Modules »: the forms that the company wrote in one of its modules. */
export function ItsForms({ module }: { module: string }) {
  const { can } = useTenant();
  const deletable = useModuleLock() === null;
  const reads = can("schemas.write");
  const { data, error } = useForms(reads);
  if (!reads) return null;
  const forms = (data ?? [])
    .filter((form) => form.module === module)
    .toSorted((a, b) => named(a.labels).localeCompare(named(b.labels), culture));
  return (
    <Family
      id="forms"
      title={t.forms.title}
      intro={t.forms.intro}
      error={error}
      items={data && forms.map(({ id, labels }) => ({ key: id, label: named(labels), to: formPath(id), deletable }))}
      add={can("schemas.create_modules") && { label: t.forms.create, to: newFormPath(module) }}
    />
  );
}
