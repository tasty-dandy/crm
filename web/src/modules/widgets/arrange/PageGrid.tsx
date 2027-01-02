/** The settings of a page that the tenant made in a module. */
import type { ReactNode } from "react";
import { useAction } from "../../../api/useAction.ts";
import type { OwnPage } from "../../../api/types/OwnPage.ts";
import { useRefresh, useRoles } from "../../../core/queries.ts";
import { roleName, useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { enumeration } from "../../../i18n/words.ts";
import type { Value } from "../../../property-grid/index.ts";
import { Button, Dialog, ErrorNote, useUnsavedChanges } from "../../../ui/controls.tsx";
import { useArrivals } from "../../schemas/objects/FieldGrid.tsx";
import {
  Grid,
  nameValues,
  renamed,
} from "../../schemas/objects/Grid.tsx";
import { groupOf, propertyOf } from "../../schemas/objects/parameters.ts";
import { pathToModule } from "../../schemas/objects/place.ts";
import { sorted } from "./editor.ts";
import { Others } from "./grids.tsx";
import { actionOf, type PageDraft } from "./pageDraft.ts";
import { usePageForm } from "./queries.ts";
import { useDeleting } from "../../schemas/objects/scope.ts";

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
  const { data: roles = [], error } = useRoles();
  const [deleting, setDeleting] = useDeleting();
  const locked = Boolean(lock);
  const isTitle = page.kind === "title";
  const asked = usePageForm(page, draft);
  const form = asked.data;
  const values: Record<string, Value> = {
    ...nameValues(draft.labels),
    key: page.key,
    in_menu: draft.in_menu,
    under: draft.under ?? "",
    follows: draft.follows ?? "",
    ...Object.fromEntries(
      roles.map(({ id, is_admin }) => [ROLE + id, is_admin || draft.roles.includes(id)]),
    ),
  };
  const properties = (form?.parameters ?? []).map((one) => {
    const property = propertyOf(one, locked);
    const nowhere = NOWHERE[one.key]?.();
    return nowhere && property.type === "choice"
      ? { ...property, required: true, choices: [{ value: "", label: nowhere }, ...property.choices] }
      : property;
  });
  const { placed, others } = sorted(errors, properties);

  function change(key: string, value: Value) {
    const labels = renamed(draft.labels, key, value);
    if (labels) return onChange?.({ ...draft, labels });
    if (key === "in_menu") return onChange?.({ ...draft, in_menu: value === true });
    // The others there are not the same.
    if (key === "under") {
      return onChange?.({ ...draft, under: value ? String(value) : null, follows: null });
    }
    if (key === "follows") return onChange?.({ ...draft, follows: value ? String(value) : null });
    const role = key.slice(ROLE.length);
    const rest = draft.roles.filter((id) => id !== role);
    onChange?.({ ...draft, roles: value ? [...rest, role] : rest });
  }
  return (
    <>
      <Grid
        subject={locked ? "page locked" : "page"}
        kind={isTitle ? t.pages.titleOf(module) : t.pages.of(module)}
        title={named(draft.labels) || named(page.labels)}
        lock={lock?.why}
        groups={(form?.groups ?? []).map(groupOf)}
        properties={properties}
        values={values}
        errors={placed}
        onChange={change}
        footer={
          <>
            <ErrorNote error={error ?? asked.error} />
            <Others texts={others} />
            {lock ? (
              lock.action
            ) : (
              leaving && (
                <Button onClick={() => setDeleting(true)}>
                  {isTitle ? t.pages.deleteTitle : t.pages.delete}
                </Button>
              )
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

/** What the menu has when nothing is chosen. */
const NOWHERE: Record<string, () => string> = {
  under: () => t.pages.firstLevel,
  follows: () => t.pages.last,
};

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
  const { perform } = useTenant();
  const refresh = useRefresh();
  const goTo = useArrivals(leave);
  const deletion = actionOf(page, "delete");
  const remove = useAction({
    mutationFn: () => perform(deletion, "DELETE", `/widgets/pages/${page.module}/${page.key}`),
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
        {[
          page.kind === "title"
            ? t.pages.titleGoes
            : page.in_menu
              ? t.pages.deleteInMenu(enumeration(roles), roles.length)
              : t.pages.deleteHidden(enumeration(roles), roles.length),
          ...(page.kind === "widgets" ? [t.pages.widgetsStay] : []),
        ].join(" ")}
      </p>
      <ErrorNote error={remove.error} />
      <div className="row">
        <Button
          primary
          busy={remove.isPending}
          onClick={() => remove.mutate()}
        >
          {page.kind === "title" ? t.pages.deleteTitle : t.pages.delete}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}
