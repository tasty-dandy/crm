/** The settings of a page that the tenant made in a module. */
import { type ReactNode, useContext, useState } from "react";
import { useAction } from "../../../api/useAction.ts";
import type { OwnPage } from "../../../api/types/OwnPage.ts";
import { Modules } from "../../../core/module.ts";
import { inOrder } from "../../../core/menu.ts";
import { useRefresh, useRoles } from "../../../core/queries.ts";
import { roleName, useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { enumeration } from "../../../i18n/words.ts";
import type { Property, Value } from "../../../property-grid/index.ts";
import { Button, Dialog, ErrorNote, useUnsavedChanges } from "../../../ui/controls.tsx";
import { useArrivals } from "../../schemas/objects/FieldGrid.tsx";
import {
  Grid,
  nameProperties,
  nameValues,
  renamed,
  translations,
} from "../../schemas/objects/Grid.tsx";
import { READ_ONLY } from "../../schemas/objects/ListGrid.tsx";
import { pathToModule } from "../../schemas/objects/place.ts";
import { sorted } from "./editor.ts";
import { Others } from "./grids.tsx";
import type { PageDraft } from "./pageDraft.ts";

const ROLE = "roles.";

type Leaving = Pick<ReturnType<typeof useUnsavedChanges>, "leave" | "release">;

interface Props {
  page: OwnPage;
  draft: PageDraft;
  /** Name of its module. */
  module: string;
  onChange?: (draft: PageDraft) => void;
  errors?: Record<string, string>;
  /** Why nothing can be changed, and what to do about it. */
  lock?: { why: ReactNode; action: ReactNode } | null;
  /** Goes elsewhere once it is deleted, whatever was not saved. */
  leaving?: Leaving;
}

export function PageGrid({ page, draft, module, onChange, errors = {}, lock, leaving }: Props) {
  const { tenant } = useTenant();
  const { data: roles = [], error } = useRoles();
  const [deleting, setDeleting] = useState(false);
  const locked = Boolean(lock);
  const entries = useEntries(page);
  const follows = draft.follows ?? "";
  // What it follows may not be known to this person.
  const known = entries.some(({ value }) => value === follows);
  const properties: Property[] = [
    ...nameProperties(tenant, locked),
    { ...READ_ONLY, key: "key", label: t.objects.key },
    { key: "in_menu", label: t.pages.inMenu, group: "menu", type: "boolean", required: true, readOnly: locked },
    ...(draft.in_menu
      ? [
          {
            key: "follows",
            label: t.pages.follows,
            group: "menu",
            type: "choice",
            required: true,
            readOnly: locked,
            choices: known ? entries : [...entries, { value: follows, label: follows }],
          } satisfies Property,
        ]
      : []),
    ...roles.map(
      (role): Property => ({
        key: ROLE + role.id,
        label: roleName(role),
        group: "roles",
        type: "check",
        ...((locked || role.is_admin || role.is_default) && { disabled: true }),
        ...(!locked && role.is_admin && { help: t.pages.administrator }),
        ...(!locked && role.is_default && { help: t.pages.member }),
      }),
    ),
  ];
  const { placed, others } = sorted(errors, properties);

  function change(key: string, value: Value) {
    const labels = renamed(draft.labels, key, value);
    if (labels) return onChange?.({ ...draft, labels });
    if (key === "in_menu") return onChange?.({ ...draft, in_menu: value === true });
    if (key === "follows") return onChange?.({ ...draft, follows: value ? String(value) : null });
    const role = key.slice(ROLE.length);
    const rest = draft.roles.filter((id) => id !== role);
    onChange?.({ ...draft, roles: value ? [...rest, role] : rest });
  }
  return (
    <>
      <Grid
        subject={locked ? "page locked" : "page"}
        kind={t.pages.of(module)}
        title={named(draft.labels) || named(page.labels)}
        lock={lock?.why}
        groups={[
          { key: "general", label: t.objects.general },
          { key: "menu", label: t.pages.menu },
          { key: "roles", label: t.pages.seenBy, help: t.pages.seenByHelp },
          ...translations(tenant),
        ]}
        properties={properties}
        values={{
          ...nameValues(draft.labels),
          key: page.key,
          in_menu: draft.in_menu,
          follows,
          ...Object.fromEntries(
            roles.map(({ id, is_admin }) => [ROLE + id, is_admin || draft.roles.includes(id)]),
          ),
        }}
        errors={placed}
        onChange={change}
        footer={
          <>
            <ErrorNote error={error} />
            <Others texts={others} />
            {lock ? (
              lock.action
            ) : (
              leaving && <Button onClick={() => setDeleting(true)}>{t.pages.delete}</Button>
            )}
          </>
        }
      />
      {deleting && leaving && (
        <PageDeletion
          page={page}
          roles={roles
            .filter(({ id, is_admin }) => is_admin || page.roles.includes(id))
            .map(roleName)}
          leaving={leaving}
          onClose={() => setDeleting(false)}
        />
      )}
    </>
  );
}

/** What it can come after in the menu, in the order that it is seen. */
function useEntries(page: OwnPage) {
  const modules = useContext(Modules);
  const items = inOrder(modules.flatMap((module) => module.menu()));
  return [
    { value: "", label: t.pages.last },
    ...items.flatMap(({ name, label, hidden }) =>
      name && !hidden && name !== page.screen ? [{ value: name, label }] : [],
    ),
  ];
}

function PageDeletion({
  page,
  roles,
  leaving: { leave, release },
  onClose,
}: {
  page: OwnPage;
  /** Names of those that see it. */
  roles: string[];
  leaving: Leaving;
  onClose: () => void;
}) {
  const name = named(page.labels);
  const { api } = useTenant();
  const refresh = useRefresh();
  const goTo = useArrivals(leave);
  const remove = useAction({
    mutationFn: () => api("DELETE", `/widgets/pages/${page.module}/${page.key}`),
    onSuccess: () => {
      // First: what is read again does not have it any more.
      release();
      goTo(pathToModule(page.module), { notice: t.pages.deleted(name) });
      void refresh();
    },
  });
  return (
    <Dialog title={t.common.deleting(name)} onClose={onClose}>
      <p>
        {page.in_menu
          ? t.pages.deleteInMenu(enumeration(roles), roles.length)
          : t.pages.deleteHidden(enumeration(roles), roles.length)}{" "}
        {t.pages.widgetsStay}
      </p>
      <ErrorNote error={remove.error} />
      <div className="row">
        <Button
          primary
          busy={remove.isPending}
          onClick={() => remove.mutate()}
        >
          {t.pages.delete}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}
