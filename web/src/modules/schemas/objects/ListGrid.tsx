import { useState } from "react";
import { useNavigate } from "react-router";
import { ApiError } from "../../../api/error.ts";
import type { Labels } from "../../../api/types/Labels.ts";
import type { ListValueDetail } from "../../../api/types/ListValueDetail.ts";
import type { ListValueInput } from "../../../api/types/ListValueInput.ts";
import type { ListValueOrder } from "../../../api/types/ListValueOrder.ts";
import type { ListValueUpdate } from "../../../api/types/ListValueUpdate.ts";
import type { StructureTable } from "../../../api/types/StructureTable.ts";
import type { ValueList } from "../../../api/types/ValueList.ts";
import type { ValueListUpdate } from "../../../api/types/ValueListUpdate.ts";
import { ENVIRONMENTS_PAGE } from "../../../core/environments.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import type { Group, Property, Value } from "../../../property-grid/index.ts";
import { Button, LinkButton, useUnsavedChanges } from "../../../ui/controls.tsx";
import { activeBranch, activeChildrenOf, childrenOf, parentOptions, pathName, pathOf } from "../valueTree.ts";
import { valueKeyFor } from "../keys.ts";
import { useSchemaChange } from "../queries.ts";
import { CancelButton, useArrivals } from "./FieldGrid.tsx";
import {
  Deletion,
  errorsOf,
  Grid,
  LABELS,
  nameProperties,
  nameValues,
  newNameProperties,
  newTranslations,
  OtherError,
  renamed,
  translations,
  useListLock,
} from "./Grid.tsx";
import {
  countOf,
  isArchived,
  linkedField,
  listUsers,
  type ListUser,
  type Scope,
  tableOf,
} from "./model.ts";
import { keyOf, namesToSend } from "./naming.ts";
import { placeAmong, placeOptions, reordered } from "./order.ts";
import { isOwn } from "./ownLists.ts";
import { pathTo } from "./place.ts";
import { useValueChange, useValueUses } from "./queries.ts";
import { useObject } from "./scope.ts";
import { blockName, shortKey } from "./TableGrid.tsx";

interface ListProps {
  table: StructureTable;
  /** All of them, archived ones included. */
  values: ListValueDetail[];
}

/** The links from the fields whose values are chosen in this list. */
const usersOf = ({ links }: Scope, table: StructureTable) =>
  links.filter(({ from, to }) => to === table.key && from !== table.key);

/** « 12 adresses », by id of value. */
function useUses(table: StructureTable) {
  const { scope } = useObject();
  const { data } = useValueUses(table.values!.path);
  // Those of the tenant tell even the archived fields.
  const users = isOwn(table)
    ? listUsers(scope, table.key).map((user) => user.table)
    : usersOf(scope, table).map(({ from }) => tableOf(scope, from));
  return ({ id }: ListValueDetail) => {
    if (!data) return "";
    const count = data[id] ?? 0;
    if (count === 0) return t.objects.unused;
    // The records of several tables have no name in common.
    return users.length === 1 && users[0] ? countOf(count, users[0]) : String(count);
  };
}

/** The values of a list, then those put aside. */
function useValueGroups({ table, values }: ListProps): Group[] {
  const { arrival, open } = useObject();
  const usesOf = useUses(table);
  const active = activeBranch(values);
  const archived = values.filter((value) => value.archived_at);
  const onOpen = (value: string) => open({ kind: "value", table: table.key, value });
  return [
    {
      key: "values",
      label: t.objects.values(String(active.length)),
      rows: {
        items: active.map((value) => ({
          key: value.id,
          label: named(value.labels),
          detail: usesOf(value),
          level: pathOf(values, value.id).length - 1,
          highlighted: value.id === arrival.added,
        })),
        empty: t.objects.noValue,
        onOpen,
      },
    },
    ...(archived.length > 0
      ? [
          {
            key: "archived",
            label: t.objects.archivedValues,
            rows: {
              items: archived.map((value) => ({
                key: value.id,
                label: pathName(values, value.id),
                detail: usesOf(value),
              })),
              empty: "",
              onOpen,
            },
          },
        ]
      : []),
  ];
}

/** Locked for good in the production: a copy is where to change a list. */
function useElsewhere() {
  const { tenant, production } = useTenant();
  return tenant.settings_locked && !production && tenant.is_admin;
}

function EnvironmentsButton() {
  const { path } = useTenant();
  return (
    <LinkButton primary to={path(ENVIRONMENTS_PAGE)}>
      {t.environments.seeEnvironments}
    </LinkButton>
  );
}

const READ_ONLY = { readOnly: true, type: "text", group: "general" } as const;

/** A list of values, and what is in it. */
export function ListGrid(props: ListProps) {
  const { scope } = useObject();
  const own = scope.ownLists.find(({ key }) => key === props.table.key);
  return own ? <OwnListGrid {...props} list={own} /> : <NativeListGrid {...props} />;
}

/** One of the CRM: only its values can change. */
function NativeListGrid({ table, values }: ListProps) {
  const { scope, arrival, open } = useObject();
  const lock = useListLock(table);
  const elsewhere = useElsewhere();
  const users = usersOf(scope, table);
  const valueGroups = useValueGroups({ table, values });
  return (
    <Grid
      subject={table.key}
      kind={t.objects.list}
      title={ownName(table.names)}
      lock={
        elsewhere ? (
          <>
            <strong>{t.environments.settingsLocked}.</strong> {t.objects.addInCopy}
          </>
        ) : (
          lock
        )
      }
      done={arrival.notice}
      groups={[{ key: "general", label: t.objects.general }, ...valueGroups]}
      properties={[
        { ...READ_ONLY, key: "key", label: t.objects.key },
        { ...READ_ONLY, key: "module", label: t.objects.module },
        ...users.map(
          (link): Property => ({
            ...READ_ONLY,
            key: link.key,
            label: t.objects.usedBy,
            onOpen: () => open({ kind: "link", link: link.key }),
          }),
        ),
        { ...READ_ONLY, key: "tree", label: t.objects.tree, type: "boolean" },
      ]}
      values={{
        key: shortKey(table.key),
        module: blockName(scope, table),
        tree: table.values!.tree,
        ...Object.fromEntries(
          users.map((link) => {
            const from = tableOf(scope, link.from)!;
            const added = linkedField(scope, link);
            const native = from.fields.find(({ key }) => key === link.field);
            const field = added ? named(added.labels) : native && ownName(native.names);
            return [link.key, [ownName(from.names), field].filter(Boolean).join(", ")];
          }),
        ),
      }}
      footer={
        elsewhere ? (
          <EnvironmentsButton />
        ) : (
          <Button
            writes
            primary
            locked={Boolean(lock)}
            onClick={() => open({ kind: "newValue", table: table.key, parent: null })}
          >
            {t.objects.addValue}
          </Button>
        )
      }
    />
  );
}

/** One that the tenant made: its name can change, and it can go once no field uses it. */
function OwnListGrid({ table, values, list }: ListProps & { list: ValueList }) {
  const { tenant, path, api } = useTenant();
  const { scope, arrival, open } = useObject();
  const navigate = useNavigate();
  const lock = useListLock(table);
  const elsewhere = useElsewhere();
  const locked = Boolean(lock);
  const valueGroups = useValueGroups({ table, values });
  const users = listUsers(scope, list.key);
  const [typed, setTyped] = useState<Labels | null>(null);
  const [done, setDone] = useState(arrival.notice ?? null);
  const [deleting, setDeleting] = useState(false);
  const leaving = useUnsavedChanges(typed !== null);
  const goTo = useArrivals(leaving.leave);
  const labels = typed ?? list.labels;
  const url = `/schemas/lists/${list.key}`;
  const save = useSchemaChange(
    (input: ValueListUpdate) => api("PUT", url, input),
    () => {
      setTyped(null);
      setDone(t.objects.saved);
    },
  );
  const remove = useSchemaChange(async () => {
    await api("DELETE", url);
    // Before the lists are read again: this one is not there any more.
    leaving.release();
    goTo(pathTo(scope.main.object), { notice: t.objects.listDeleted(named(list.labels)) });
  });

  /** Its link if the diagram shows it, or else the field itself. */
  function openUser({ field, table: from }: ListUser) {
    if (scope.links.some(({ key }) => key === field.id)) open({ kind: "link", link: field.id });
    else if (from) {
      const place = { kind: "field", table: from.key, field: field.id } as const;
      void navigate(path(pathTo(from.object, place)));
    }
  }
  const properties: Property[] = [
    ...nameProperties(tenant, locked, t.objects.renameListHelp),
    { ...READ_ONLY, key: "key", label: t.objects.key },
    ...(users.length === 0 ? [{ ...READ_ONLY, key: "users", label: t.objects.usedBy }] : []),
    ...users.map(
      (user, index): Property => ({
        ...READ_ONLY,
        key: user.field.id,
        label: t.objects.usedBy,
        ...(user.table && { onOpen: () => openUser(user) }),
        // Once is enough.
        ...(index === users.length - 1 && !locked && { help: t.objects.listStays(users.length) }),
      }),
    ),
    { ...READ_ONLY, key: "tree", label: t.objects.tree, type: "boolean" },
  ];
  const errors = errorsOf(save.error, properties);
  if (save.error instanceof ApiError && save.error.field) {
    const { field, reason } = save.error;
    // Nothing to choose here: only the name can change.
    if (reason?.reason === "list_exists") errors[field] = t.objects.listNameTaken(reason.name);
  }
  return (
    <>
      <Grid
        subject={table.key}
        kind={t.objects.list}
        title={named(list.labels)}
        lock={elsewhere ? t.objects.changeInCopy : lock}
        done={done}
        groups={[
          { key: "general", label: t.objects.general },
          ...translations(tenant),
          ...valueGroups,
        ]}
        properties={properties}
        values={{
          ...nameValues(labels),
          key: list.key,
          users: t.objects.noUser,
          tree: list.tree,
          ...Object.fromEntries(users.map((user) => [user.field.id, userName(scope, user)])),
        }}
        onChange={(key, value) => {
          setTyped(renamed(labels, key, value));
          setDone(null);
        }}
        errors={errors}
        {...(!locked && { onSubmit: () => !save.isPending && save.mutate({ labels }) })}
        footer={
          elsewhere ? (
            <EnvironmentsButton />
          ) : (
            <>
              <OtherError error={save.error} properties={properties} />
              <Button
                type={locked ? "button" : "submit"}
                primary
                locked={locked}
                busy={save.isPending}
              >
                {t.common.save}
              </Button>
              <Button
                writes
                locked={locked}
                onClick={() => open({ kind: "newValue", table: table.key, parent: null })}
              >
                {t.objects.addValue}
              </Button>
              {users.length === 0 && (
                <Button locked={locked} onClick={() => setDeleting(true)}>
                  {t.common.delete}
                </Button>
              )}
            </>
          )
        }
      />
      {deleting && (
        <Deletion
          name={named(list.labels)}
          what={t.objects.deleteList}
          error={remove.error}
          busy={remove.isPending}
          onConfirm={() => remove.mutate(undefined)}
          onClose={() => setDeleting(false)}
        >
          {t.objects.listUnused(values.length)}
        </Deletion>
      )}
      {leaving.dialog}
    </>
  );
}

/** « Comptes, Origine du contact », or the group of fields when no table has it. */
function userName(scope: Scope, { field, table }: ListUser): string {
  const group = scope.schemas.find(({ id }) => id === field.schema_id)!;
  const name = `${table ? ownName(table.names) : group.name}, ${named(field.labels)}`;
  return isArchived(scope, field) ? t.objects.archivedUser(name) : name;
}

interface Draft {
  labels: Labels;
  parent: string | null;
  /** What comes before it. */
  after: string;
}

/** The first level of a tree: nothing contains it. */
const TOP = "top";

/** Name, place in the tree, and place among its siblings. */
function valueProperties(
  values: ListValueDetail[],
  draft: Draft,
  tree: boolean,
  readOnly: boolean,
  value?: ListValueDetail,
): Property[] {
  const siblings = activeChildrenOf(values, draft.parent);
  const common = { group: "general", type: "choice", required: true, readOnly } as const;
  return [
    ...(tree
      ? [
          {
            ...common,
            key: "parent_id",
            label: t.objects.partOf,
            choices: [{ value: TOP, label: t.objects.noParent }, ...parentOptions(values, value)],
            ...(!readOnly && !value && { help: t.objects.topHelp }),
            ...(!readOnly &&
              value &&
              childrenOf(values, value.id).length > 0 && { help: t.objects.moveHelp }),
          },
        ]
      : []),
    ...(value?.archived_at
      ? []
      : [
          {
            ...common,
            key: "after",
            label: t.objects.place,
            choices: placeOptions(siblings, value?.id),
          },
        ]),
  ];
}

const draftValues = ({ labels, parent, after }: Draft): Record<string, Value> => ({
  ...nameValues(labels),
  parent_id: parent ?? TOP,
  after,
});

function changed(draft: Draft, values: ListValueDetail[], key: string, value: Value, id?: string): Draft {
  const labels = renamed(draft.labels, key, value);
  if (labels) return { ...draft, labels };
  if (key === "after") return { ...draft, after: String(value) };
  if (key !== "parent_id") return draft;
  const parent = value === TOP ? null : String(value);
  // Its new siblings, or its own ones if it goes back.
  const own = values.find((one) => one.id === id);
  const siblings = activeChildrenOf(values, parent);
  return { ...draft, parent, after: placeAmong(siblings, own?.id) };
}

/** What the server is told. */
const updateOf = ({ labels, parent }: Draft): ListValueUpdate => ({ labels, parent_id: parent });
const orderOf = (values: string[], { parent }: Draft): ListValueOrder => ({
  parent_id: parent,
  values,
});

/** A value that exists. */
export function ValueGrid({ table, values, value }: ListProps & { value: ListValueDetail }) {
  const { tenant, api } = useTenant();
  const { scope, arrival, open } = useObject();
  const lock = useListLock(table);
  const usesOf = useUses(table);
  const locked = Boolean(lock);
  const { path: list, tree } = table.values!;
  const archived = value.archived_at !== null;
  const frozen = locked || archived;
  const children = childrenOf(values, value.id);
  const siblings = activeChildrenOf(values, value.parent_id);
  // What the CRM has a type for always needs one of them.
  const last = !tree && !isOwn(table) && !archived && siblings.length === 1;

  const saved: Draft = {
    labels: value.labels,
    parent: value.parent_id,
    after: placeAmong(siblings, value.id),
  };
  const [typed, setTyped] = useState<Draft | null>(null);
  const [done, setDone] = useState(arrival.notice ?? null);
  const [deleting, setDeleting] = useState(false);
  const draft = typed ?? saved;
  const leaving = useUnsavedChanges(typed !== null);
  const goTo = useArrivals(leaving.leave);
  const url = `${list}/${value.id}`;
  const save = useValueChange(
    list,
    async (sent: Draft) => {
      const moved = sent.parent !== saved.parent;
      if (sent.labels !== saved.labels || moved) await api("PUT", url, updateOf(sent));
      const others = activeChildrenOf(values, sent.parent);
      // The server puts it after its new siblings.
      if (sent.after !== (moved ? placeAmong(others) : saved.after)) {
        const ids = reordered(others, value.id, sent.after);
        await api("PUT", `${list}/order`, orderOf(ids, sent));
      }
    },
    () => {
      setTyped(null);
      setDone(t.objects.saved);
    },
  );
  const setArchived = useValueChange(
    list,
    (to: "archive" | "restore") => api("POST", `${url}/${to}`),
    () => {
      setTyped(null);
      setDone(null);
    },
  );
  const { object } = scope.main;
  const remove = useValueChange(list, async () => {
    await api("DELETE", url);
    // Before the list is read again: this value is not there any more.
    leaving.release();
    goTo(pathTo(object, { kind: "table", table: table.key }), {
      notice: t.objects.valueDeleted(named(value.labels)),
    });
  });

  const properties: Property[] = [
    ...nameProperties(tenant, frozen, t.objects.renameHelp),
    { key: "key", label: t.objects.key, group: "general", type: "text", readOnly: true },
    {
      key: "list",
      label: t.objects.kinds.value,
      group: "general",
      type: "text",
      readOnly: true,
      onOpen: () => open({ kind: "table", table: table.key }),
    },
    ...valueProperties(values, draft, tree, frozen, value),
    { key: "uses", label: t.objects.chosenOn, group: "usage", type: "text", readOnly: true },
  ];
  const groups: Group[] = [
    { key: "general", label: t.objects.general },
    ...translations(tenant),
    { key: "usage", label: t.objects.usage },
  ];
  const deleteButton = !value.used && children.length === 0 && (
    <Button locked={locked} idle={last} onClick={() => setDeleting(true)}>
      {t.common.delete}
    </Button>
  );
  return (
    <>
      <Grid
        subject={value.id}
        kind={t.objects.valueOf(ownName(table.names))}
        title={named(value.labels)}
        lock={lock}
        warning={
          archived ? (tree ? t.objects.branchArchived : t.objects.valueArchived) : undefined
        }
        done={done}
        groups={groups}
        properties={properties}
        values={{
          ...draftValues(draft),
          key: value.key,
          list: ownName(table.names),
          uses: usesOf(value),
        }}
        onChange={(key, entered) => {
          setTyped(changed(draft, values, key, entered, value.id));
          setDone(null);
        }}
        errors={errorsOf(save.error, properties)}
        {...(!frozen && { onSubmit: () => !save.isPending && save.mutate(draft) })}
        footer={
          <>
            <OtherError error={save.error ?? setArchived.error} properties={properties} />
            {last && <p className="help">{t.objects.keepOne}</p>}
            {archived ? (
              <>
                <Button
                  writes
                  primary
                  locked={locked}
                  busy={setArchived.isPending}
                  onClick={() => setArchived.mutate("restore")}
                >
                  {t.common.restore}
                </Button>
                {deleteButton}
              </>
            ) : (
              <>
                <Button
                  type={locked ? "button" : "submit"}
                  primary
                  locked={locked}
                  busy={save.isPending}
                >
                  {t.common.save}
                </Button>
                {tree && (
                  <Button
                    writes
                    locked={locked}
                    onClick={() => open({ kind: "newValue", table: table.key, parent: value.id })}
                  >
                    {t.objects.addValueIn(named(value.labels))}
                  </Button>
                )}
                {deleteButton || (
                  <Button
                    writes
                    locked={locked}
                    idle={last}
                    busy={setArchived.isPending}
                    onClick={() => setArchived.mutate("archive")}
                  >
                    {t.common.archive}
                  </Button>
                )}
              </>
            )}
          </>
        }
      />
      {deleting && (
        <Deletion
          name={named(value.labels)}
          what={t.objects.deleteValue}
          error={remove.error}
          busy={remove.isPending}
          onConfirm={() => remove.mutate(undefined)}
          {...(!archived && {
            onArchive: () => {
              setDeleting(false);
              setArchived.mutate("archive");
            },
          })}
          onClose={() => setDeleting(false)}
        >
          {t.objects.valueUnused}
        </Deletion>
      )}
      {leaving.dialog}
    </>
  );
}

/** A value to add to a list. `parent`: the one that it is a part of. */
export function NewValueGrid({ table, values, parent }: ListProps & { parent: string | null }) {
  const { tenant, api } = useTenant();
  const { scope } = useObject();
  const lock = useListLock(table);
  const locked = Boolean(lock);
  const { path: list, tree } = table.values!;
  const [draft, setDraft] = useState<Draft>(() => ({
    labels: {},
    parent,
    after: placeAmong(activeChildrenOf(values, parent)),
  }));
  /** `null` until someone changes the one made from the name. */
  const [typedKey, setTypedKey] = useState<string | null>(null);
  const [touched, setTouched] = useState(false);
  const taken = values.map((value) => value.key);
  const key = typedKey ?? keyOf(draft.labels, taken, valueKeyFor);
  const leaving = useUnsavedChanges(touched);
  const goTo = useArrivals(leaving.leave);
  const { object } = scope.main;
  const add = useValueChange(
    list,
    async (sent: Draft) => {
      const labels = namesToSend(tenant, sent.labels, LABELS);
      const input: ListValueInput = { ...updateOf({ ...sent, labels }), ...(key && { key }) };
      const all = await api<ListValueDetail[]>("POST", list, input);
      const id = all.find((one) => !values.some((known) => known.id === one.id))?.id;
      const siblings = activeChildrenOf(values, sent.parent);
      if (id && sent.after !== placeAmong(siblings)) {
        const ids = reordered(siblings, id, sent.after);
        await api("PUT", `${list}/order`, orderOf(ids, sent));
      }
      return { id, labels: sent.labels };
    },
    ({ id, labels }) => {
      leaving.release();
      goTo(pathTo(object, { kind: "table", table: table.key }), {
        notice: t.objects.valueCreated(named(labels)),
        ...(id && { added: id }),
      });
    },
  );
  const properties = [
    ...newNameProperties(tenant, locked),
    {
      key: "key",
      label: t.objects.key,
      group: "general",
      type: "text",
      readOnly: locked,
      help: t.objects.keyHelp,
    } as const,
    ...valueProperties(values, draft, tree, locked),
  ];
  return (
    <>
      <Grid
        subject="new"
        kind={ownName(table.names)}
        title={t.objects.newValue}
        lock={lock}
        groups={[{ key: "general", label: t.objects.general }, ...newTranslations(tenant)]}
        properties={properties}
        values={{ ...draftValues(draft), key }}
        onChange={(property, entered) => {
          // Emptied, it follows the name again.
          if (property === "key") setTypedKey(String(entered ?? "") || null);
          else setDraft(changed(draft, values, property, entered));
          setTouched(true);
        }}
        errors={errorsOf(add.error, properties)}
        onSubmit={() => !add.isPending && !locked && add.mutate(draft)}
        footer={
          <>
            <OtherError error={add.error} properties={properties} />
            <Button type="submit" primary locked={locked} busy={add.isPending}>
              {t.common.add}
            </Button>
            <CancelButton
              to={
                parent
                  ? { kind: "value", table: table.key, value: parent }
                  : { kind: "table", table: table.key }
              }
            />
          </>
        }
      />
      {leaving.dialog}
    </>
  );
}
