import { NavLink } from "react-router";
import { useTenant } from "../../../core/tenant.ts";
import { culture, t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { ErrorNote } from "../../../ui/controls.tsx";
import { Icon } from "../../../ui/Icon.tsx";
import { formPath, newFormPath } from "./address.ts";
import { useForms } from "./queries.ts";

/** In « Modules »: the forms that the company wrote in one of its modules. */
export function ItsForms({ module }: { module: string }) {
  const { path, can } = useTenant();
  const reads = can("schemas.write");
  const { data, error } = useForms(reads);
  if (!reads) return null;
  const forms = (data ?? [])
    .filter((form) => form.module === module)
    .toSorted((a, b) => named(a.labels).localeCompare(named(b.labels), culture));
  return (
    <nav aria-label={t.forms.itsForms} className="objects-lists">
      <h2>{t.forms.itsForms}</h2>
      <ErrorNote error={error} />
      {data && forms.length === 0 && <p className="muted">{t.forms.none}</p>}
      <ul>
        {forms.map(({ id, labels }) => (
          <li key={id}>
            <NavLink to={path(formPath(id))}>{named(labels)}</NavLink>
          </li>
        ))}
        {can("schemas.create_modules") && (
          <li key="+">
            <NavLink className="objects-add" to={path(newFormPath(module))}>
              <Icon name="plus" size={16} /> {t.forms.create}
            </NavLink>
          </li>
        )}
      </ul>
    </nav>
  );
}
