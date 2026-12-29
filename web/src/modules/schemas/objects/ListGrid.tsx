import { useState } from "react";
import type { Labels } from "../../../api/types/Labels.ts";
import type { StructureTable } from "../../../api/types/StructureTable.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import type { Group, Property, Value } from "../../../property-grid/index.ts";
import { Button, useUnsavedChanges } from "../../../ui/controls.tsx";
import { activeBranch, activeChildrenOf, childrenOf, parentOptions, pathName, pathOf } from "../valueTree.ts";
import { CancelButton, useArrivals } from "./FieldGrid.tsx";
import {
  Deletion,
  errorsOf,
  Grid,
  nameProperties,
  nameValues,
  OtherError,
  renamed,
  translations,
  useListLock,
} from "./Grid.tsx";
import { countOf, type Scope, tableOf } from "./model.ts";
import { placeAmong, placeOptions, reordered } from "./order.ts";
import { pathTo } from "./place.ts";
import { type ListValue, useValueChange, useValueUses } from "./queries.ts";
import { useObject } from "./scope.ts";
import { blockName, shortKey } from "./TableGrid.tsx";

interface ListProps {
  table: StructureTable;
  /** All of them, archived ones included. */
  values: ListValue[];
}

/** The links from the fields whose values are chosen in this list. */
const usersOf = ({ links }: Scope, table: StructureTable) =>
  links.filter(({ from, to }) => to === table.key && from !== table.key);

/** « 12 adresses », by id of value. */
function useUses(table: StructureTable) {
  const { scope } = useObject();
  const { data } = useValueUses(table.values!.path);
  const users = usersOf(scope, table);
  return ({ id }: ListValue) => {
    if (!data) return "";
    const count = data[id] ?? 0;
    if (count === 0) return t.objects.unused;
    // The records of several tables have no name in common.
    return users.length === 1 ? countOf(count, tableOf(scope, users[0]!.from)!) : String(count);
  };
}

/** A list of values, and what is in it. */
export function ListGrid({ table, values }: ListProps) {
  const { scope, arrival, open } = useObject();
  const lock = useListLock();
  const usesOf = useUses(table);
  const { tree } = table.values!;
  const users = usersOf(scope, table);
  const active = activeBranch(values);
  const archived = values.filter((value) => value.archived_at);
  const openValue = (value: string) => open({ kind: "value", table: table.key, value });
  const readOnly = { readOnly: true, type: "text", group: "general" } as const;
  return (
    <Grid
      subject={table.key}
      kind={t.objects.list}
      title={ownName(table.names)}
      lock={lock}
      done={arrival.notice}
      groups={[
        { key: "general", label: t.objects.general },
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
            onOpen: openValue,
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
                  onOpen: openValue,
                },
              },
            ]
          : []),
      ]}
      properties={[
        { ...readOnly, key: "key", label: t.objects.key },
        { ...readOnly, key: "module", label: t.objects.module },
        ...users.map(
          (link): Property => ({
            ...readOnly,
            key: link.key,
            label: t.objects.usedBy,
            onOpen: () => open({ kind: "link", link: link.key }),
          }),
        ),
        { ...readOnly, key: "tree", label: t.objects.tree, type: "boolean" },
      ]}
      values={{
        key: shortKey(table.key),
        module: blockName(scope, table),
        tree,
        ...Object.fromEntries(
          users.map((link) => {
            const from = tableOf(scope, link.from)!;
            const field = from.fields.find(({ key }) => key === link.field);
            const names = [from.names, ...(field ? [field.names] : [])];
            return [link.key, names.map(ownName).join(", ")];
          }),
        ),
      }}
      footer={
        <Button
          writes
          primary
          locked={Boolean(lock)}
          onClick={() => open({ kind: "newValue", table: table.key, parent: null })}
        >
          {t.objects.addValue}
        </Button>
      }
    />
  );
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
  values: ListValue[],
  draft: Draft,
  tree: boolean,
  readOnly: boolean,
  value?: ListValue,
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
            ...(value &&
              !readOnly &&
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

function changed(draft: Draft, values: ListValue[], key: string, value: Value, id?: string): Draft {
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

/** What the server is told. Only the values of a tree have a parent. */
const inputOf = ({ labels, parent }: Draft, tree: boolean) =>
  tree ? { labels, parent_id: parent } : { labels };
const orderOf = (ids: string[], { parent }: Draft, tree: boolean) =>
  tree ? { parent_id: parent, industries: ids } : { types: ids };

/** A value that exists. */
export function ValueGrid({ table, values, value }: ListProps & { value: ListValue }) {
  const { tenant, api } = useTenant();
  const { scope, arrival, open } = useObject();
  const lock = useListLock();
  const usesOf = useUses(table);
  const locked = Boolean(lock);
  const { path: list, tree } = table.values!;
  const archived = value.archived_at !== null;
  const frozen = locked || archived;
  const children = childrenOf(values, value.id);
  const siblings = activeChildrenOf(values, value.parent_id);
  // What is made of types always needs one of them.
  const last = !tree && !archived && siblings.length === 1;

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
      if (sent.labels !== saved.labels || moved) await api("PUT", url, inputOf(sent, tree));
      const others = activeChildrenOf(values, sent.parent);
      // The server puts it after its new siblings.
      if (sent.after !== (moved ? placeAmong(others) : saved.after)) {
        const ids = reordered(others, value.id, sent.after);
        await api("PUT", `${list}/order`, orderOf(ids, sent, tree));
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
  const lock = useListLock();
  const locked = Boolean(lock);
  const { path: list, tree } = table.values!;
  const [draft, setDraft] = useState<Draft>(() => ({
    labels: {},
    parent,
    after: placeAmong(activeChildrenOf(values, parent)),
  }));
  const [touched, setTouched] = useState(false);
  const leaving = useUnsavedChanges(touched);
  const goTo = useArrivals(leaving.leave);
  const { object } = scope.main;
  const add = useValueChange(
    list,
    async (sent: Draft) => {
      const all = await api<ListValue[]>("POST", list, inputOf(sent, tree));
      const id = all.find((one) => !values.some((known) => known.id === one.id))?.id;
      const siblings = activeChildrenOf(values, sent.parent);
      if (id && sent.after !== placeAmong(siblings)) {
        const ids = reordered(siblings, id, sent.after);
        await api("PUT", `${list}/order`, orderOf(ids, sent, tree));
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
    ...nameProperties(tenant, locked),
    ...valueProperties(values, draft, tree, locked),
  ];
  return (
    <>
      <Grid
        subject="new"
        kind={ownName(table.names)}
        title={t.objects.newValue}
        lock={lock}
        groups={[{ key: "general", label: t.objects.general }, ...translations(tenant)]}
        properties={properties}
        values={draftValues(draft)}
        onChange={(key, entered) => {
          setDraft(changed(draft, values, key, entered));
          setTouched(true);
        }}
        errors={errorsOf(add.error, properties)}
        onSubmit={() => !add.isPending && !locked && add.mutate(draft)}
        footer={
          <>
            <OtherError error={add.error} properties={properties} />
            <Button type="submit" primary locked={locked} busy={add.isPending}>
              {t.objects.createValue}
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
