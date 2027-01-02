/** What a role allows, whatever the blocks installed: the server tells what there is. */
import { useContext } from "react";
import type { Grant } from "../api/types/Grant.ts";
import type { Scope } from "../api/types/Scope.ts";
import type { Role } from "../api/types/Role.ts";
import { t } from "../i18n/index.ts";
import { ownName } from "../i18n/names.ts";
import { capital, type PermissionTexts } from "../i18n/words.ts";
import { Modules, type ScreenModule } from "./module.ts";

/** What can be done with every type of record, in the order of the columns. */
export const ACTIONS = ["read", "write", "archive", "merge"] as const;
type Action = (typeof ACTIONS)[number];

export interface Rights {
  /**
   * One for each type of record: its name, the permission of each action, and
   * whether a role can limit which ones are seen. What has rights of its own in
   * them comes after it, and says so with `of`: the name of the type of record.
   */
  records: {
    name: string;
    grants: Partial<Record<Action, string>>;
    scoped: boolean;
    of?: string;
  }[];
  /** The other permissions. */
  others: { name: string; label: string; help?: string }[];
}

export function rightsOf(grants: Grant[], modules: ScreenModule[]): Rights {
  const items = modules.flatMap(({ menu }) => menu());
  const known = (read: string) => {
    const module = read.slice(0, -".read".length);
    const names = ACTIONS.map((action) => [action, `${module}.${action}`] as const);
    return Object.fromEntries(
      names.filter(([, name]) => grants.some((grant) => grant.name === name)),
    );
  };
  const records = grants.flatMap(({ name: read, scoped }) => {
    const item = items.find(({ permission }) => permission === read);
    if (!item || !read.endsWith(".read")) return [];
    const parts = grants.flatMap(({ name, needs, part }) =>
      part && needs === read
        ? [{ name: ownName(part), grants: known(name), scoped: false, of: item.label }]
        : [],
    );
    return [{ name: item.label, grants: known(read), scoped }, ...parts];
  });
  const shown = new Set<string>(records.flatMap((record) => Object.values(record.grants)));
  const others = grants
    .filter(({ name }) => !shown.has(name))
    .map(({ name }) => {
      const help = t.permissionHelp[name as keyof PermissionTexts];
      return {
        name,
        label: capital(t.permissions[name as keyof PermissionTexts] ?? name),
        ...(help && { help }),
      };
    });
  return { records, others };
}

export function useRights(grants: Grant[]): Rights {
  return rightsOf(grants, useContext(Modules));
}

/** « Comptes, Conditions commerciales », away from the line of its type of record. */
export const nameIn = ({ name, of }: Rights["records"][number]) => (of ? `${of}, ${name}` : name);

/** « Comptes : voir, créer et modifier. Contacts : tout (fiches de son équipe). » */
export function summaryOf(
  { permissions, scopes }: Pick<Role, "permissions" | "scopes">,
  { records, others }: Rights,
): string {
  const parts = records.flatMap((record) => {
    const { grants } = record;
    const known = ACTIONS.filter((action) => grants[action]);
    const given = known.filter((action) => permissions.includes(grants[action]!));
    if (!given.length) return [];
    const all = given.length > 1 && given.length === known.length;
    const actions = all ? t.roles.everything : given.map((action) => t.roles[action]).join(", ");
    const scope = scopes[grants.read ?? ""];
    const limit = scope ? ` (${t.roles.limits[scope]})` : "";
    return [nameIn(record) + t.common.colon + actions + limit];
  });
  for (const { name, label } of others) if (permissions.includes(name)) parts.push(label);
  return parts.length ? parts.map((part) => `${part}.`).join(" ") : t.roles.nothing;
}

/** « Comptes : archiver », for each of these permissions. */
export function labelsOf(permissions: string[], { records, others }: Rights): string[] {
  const ofRecords = records.flatMap((record) =>
    ACTIONS.filter((action) => permissions.includes(record.grants[action] ?? "")).map(
      (action) => nameIn(record) + t.common.colon + t.roles[action],
    ),
  );
  const rest = others.filter(({ name }) => permissions.includes(name)).map(({ label }) => label);
  return [...ofRecords, ...rest];
}

/** Without what these permissions, and no other, could not fill: no empty line is left. */
export const rightsAmong = ({ records, others }: Rights, permissions: string[]): Rights => ({
  records: records.filter(({ grants }) =>
    Object.values(grants).some((name) => permissions.includes(name)),
  ),
  others: others.filter(({ name }) => permissions.includes(name)),
});

/** Gives or takes a permission, with those that go with it. */
export function withPermission(
  permissions: string[],
  { name, given }: { name: string; given: boolean },
  grants: Grant[],
): string[] {
  if (given) {
    const needed = grants.find((grant) => grant.name === name)?.needs;
    const all = [...new Set([...permissions, name])];
    return needed ? withPermission(all, { name: needed, given }, grants) : all;
  }
  const useless = grants.filter(({ needs }) => needs === name);
  return useless.reduce(
    (left, grant) => withPermission(left, { name: grant.name, given }, grants),
    permissions.filter((one) => one !== name),
  );
}

export type Scopes = Role["scopes"];

/** Which records are seen with a permission: `null` for all of them. */
export function withScope(scopes: Scopes, permission: string, scope: Scope | null): Scopes {
  const { [permission]: _, ...others } = scopes;
  return scope ? { ...others, [permission]: scope } : others;
}

/** Without those that say nothing: their permission is not given. */
export const usefulScopes = (scopes: Scopes, permissions: string[]): Scopes =>
  Object.fromEntries(Object.entries(scopes).filter(([name]) => permissions.includes(name)));
