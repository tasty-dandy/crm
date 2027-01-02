/** The roles that something is for, as lines to tick in a grid. Without any, it is for everyone. */
import type { Role } from "../../api/types/Role.ts";
import { roleName } from "../../core/names.ts";
import { t } from "../../i18n/index.ts";
import type { Property, Value } from "../../property-grid/index.ts";

const ROLE = "roles.";

/** One that is not known here stays until someone unticks it. The administrators always can. */
export function roleProperties(
  all: Role[],
  chosen: string[],
  group: string,
  readOnly = false,
): Property[] {
  const known = all.filter(({ is_admin }) => !is_admin);
  const gone = all.length > 0 ? chosen.filter((id) => known.every((role) => role.id !== id)) : [];
  const line = (id: string, label: string): Property => ({
    key: ROLE + id,
    label,
    group,
    type: "check",
    disabled: readOnly,
  });
  return [
    ...known.map((role) => line(role.id, roleName(role))),
    ...gone.map((id) => ({ ...line(id, t.buttons.unknownRole), help: t.buttons.unknownRoleHelp })),
  ];
}

export const roleValues = (properties: Property[], chosen: string[]): Record<string, Value> =>
  Object.fromEntries(
    properties
      .filter(({ key }) => key.startsWith(ROLE))
      .map(({ key }) => [key, chosen.includes(key.slice(ROLE.length))]),
  );

/** `null` when it is about something else. */
export function rolesWith(chosen: string[], property: string, value: Value): string[] | null {
  if (!property.startsWith(ROLE)) return null;
  const role = property.slice(ROLE.length);
  const others = chosen.filter((one) => one !== role);
  return value === true ? [...others, role] : others;
}
