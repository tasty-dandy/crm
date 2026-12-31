import { useQueries } from "@tanstack/react-query";
import { type ReactNode, useContext } from "react";
import { Link } from "react-router";
import type { OffRule } from "../../../api/types/OffRule.ts";
import { Modules } from "../../../core/module.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { OFF_RULE } from "../offRule.ts";
import { countOf, type FieldUser, inText, isArchived, ownerOf, userName } from "./model.ts";
import { hasRules } from "./rules.ts";
import { useObject } from "./scope.ts";

/**
 * How many records do not respect what these fields ask, with where to see them. Nothing for the
 * fields that all of them respect, nor for the records that this person cannot read.
 */
export function useOffRules(users: FieldUser[], named = false): ReactNode {
  const { tenant, can, path, api } = useTenant();
  const { scope } = useObject();
  const menu = useContext(Modules).flatMap((module) => module.menu());
  const asked = users.flatMap((user) => {
    const { field, table } = user;
    const owner = table?.target && ownerOf(scope, table);
    if (!owner || !can(owner.read) || !hasRules(field) || isArchived(scope, field)) return [];
    return [{ user, field, owner, target: table.target }];
  });
  const answers = useQueries({
    queries: asked.map(({ field, target }) => ({
      // Read again with the schemas, once they change.
      queryKey: [tenant.id, "schemas", "off_rule", field.id],
      queryFn: () => api<OffRule>("GET", `/schemas/tables/${target}/off_rule/${field.id}`),
    })),
  });
  const notices = asked.flatMap(({ user, field, owner }, index) => {
    const found = answers[index]?.data;
    if (!found?.count) return [];
    const { count, partial } = found;
    const list = menu.find(({ permission }) => permission === owner.read)?.path;
    const filter = new URLSearchParams({ [OFF_RULE]: field.id });
    return [
      <span key={field.id}>
        {named && (
          <>
            <strong>{userName(scope, user)}</strong>
            {t.common.colon}
          </>
        )}
        {t.norms.off(countOf(count, owner), count, partial, field.norm !== null)}{" "}
        {list && (
          <Link to={path(`${list}?${filter}`)}>{t.norms.see(count, inText(owner.names))}</Link>
        )}
      </span>,
    ];
  });
  return notices.length > 0 && <span className="notices">{notices}</span>;
}
