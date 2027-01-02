import { useRef, useState } from "react";
import { useNavigate } from "react-router";
import { ApiError } from "../../../api/error.ts";
import type { ActionForm } from "../../../api/types/ActionForm.ts";
import type { Labels } from "../../../api/types/Labels.ts";
import type { ListValueDetail } from "../../../api/types/ListValueDetail.ts";
import type { ListValueInput } from "../../../api/types/ListValueInput.ts";
import type { ListValueOrder } from "../../../api/types/ListValueOrder.ts";
import type { ListValueUpdate } from "../../../api/types/ListValueUpdate.ts";
import type { ModuleAction } from "../../../api/types/ModuleAction.ts";
import type { StructureTable } from "../../../api/types/StructureTable.ts";
import type { ValueList } from "../../../api/types/ValueList.ts";
import type { ValueListUpdate } from "../../../api/types/ValueListUpdate.ts";
import { ENVIRONMENTS_PAGE } from "../../../core/environments.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import type { Group, Property, Value } from "../../../property-grid/index.ts";
import {
  Button,
  Dialog,
  ErrorNote,
  LinkButton,
  Loading,
  SaveButton,
  useUnsavedChanges,
} from "../../../ui/controls.tsx";
import { dayOf, list } from "../../../ui/format.ts";
import { useTyped } from "../../../ui/typing.ts";
import {
  activeBranch,
  activeChildrenOf,
  childrenOf,
  isWithdrawn,
  parentOptions,
  pathName,
  pathOf,
  withdrawnBranch,
} from "../valueTree.ts";
import { valueKeyFor } from "../keys.ts";
import { useSchemaChange } from "../queries.ts";
import { Asked } from "./Asked.tsx";
import { useArrivals } from "./FieldGrid.tsx";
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
  useNamedElsewhere,
  useListLock,
} from "./Grid.tsx";
import {
  countOf,
  linkedField,
  listUsers,
  type FieldUser,
  type Scope,
  tableOf,
  userName,
} from "./model.ts";
import { keyOf, namesToSend } from "./naming.ts";
import { placeAmong, placeOptions, reordered } from "./order.ts";
import { isOwn } from "./ownLists.ts";
import { groupOf, propertyOf } from "./parameters.ts";
import { pathTo } from "./place.ts";
import { useValueChange, useValueUses } from "./queries.ts";
import { useDeleting, useObject } from "./scope.ts";
import { shortKey, useModuleName } from "./TableGrid.tsx";

interface ListProps {
  table: StructureTable;
  /** All of them, withdrawn ones included. */
  values: ListValueDetail[];
}

/** The links from the fields whose values are chosen in this list. */
const usersOf = ({ links }: Scope, table: StructureTable) =>
  links.filter(({ from, to }) => to === table.key && from !== table.key);

/** « 12 comptes et 3 contacts », and how many they are. */
interface Records {
  text: string;
  count: number;
}

/** The records that have a value: by itself, or with what it contains. `null` until known. */
function useUses(table: StructureTable) {
  const { scope } = useObject();
  const { data, error } = useValueUses(table.values!.path);
  const { tables } = scope.structure;
  const records = (value: ListValueDetail, of: "count" | "with_parts"): Records | null => {
    if (!data) return null;
    // It can only be there for what it contains.
    const uses = (data[value.id] ?? []).filter((use) => use[of] > 0);
    const texts = uses.map((use) => {
      const found = tables.find(({ key }) => key === use.table);
      return found ? countOf(use[of], found) : t.records.items(use[of]);
    });
    return { text: list(texts), count: uses.reduce((sum, use) => sum + use[of], 0) };
  };
  return {
    records,
    error,
    /** At the end of a line. */
    detail: (value: ListValueDetail) => {
      const found = records(value, "count");
      return found && (found.text || t.objects.unused);
    },
  };
}

/** The values of a list, then those withdrawn. */
function useValueGroups({ table, values }: ListProps): Group[] {
  const { arrival, open } = useObject();
  const { detail } = useUses(table);
  const active = activeBranch(values);
  const withdrawn = withdrawnBranch(values);
  const onOpen = (value: string) => open({ kind: "value", table: table.key, value });
  return [
    {
      key: "values",
      label: t.objects.values(String(active.length)),
      rows: {
        items: active.map((value) => ({
          key: value.id,
          label: named(value.labels),
          detail: detail(value) ?? "",
          level: pathOf(values, value.id).length - 1,
          highlighted: value.id === arrival.added,
        })),
        empty: t.objects.noValue,
        onOpen,
      },
    },
    ...(withdrawn.length > 0
      ? [
          {
            key: "withdrawn",
            label: t.objects.withdrawnValues,
            rows: {
              items: withdrawn.map((value) => ({
                key: value.id,
                label: pathName(values, value.id),
                detail: detail(value) ?? "",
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
export function useElsewhere() {
  const { tenant, production } = useTenant();
  return tenant.settings_locked && !production && tenant.is_admin;
}

export function EnvironmentsButton() {
  const { path } = useTenant();
  return (
    <LinkButton primary to={path(ENVIRONMENTS_PAGE)}>
      {t.environments.seeEnvironments}
    </LinkButton>
  );
}

export const READ_ONLY = { readOnly: true, type: "text", group: "general" } as const;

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
  const module = useModuleName(table);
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
        module,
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
const OwnListGrid = (props: ListProps & { list: ValueList }) => (
  <Asked path={`lists/${props.list.key}`}>{(form) => <Known {...props} form={form} />}</Asked>
);

function Known({
  table,
  values,
  list,
  form,
}: ListProps & { list: ValueList; form: ActionForm }) {
  const { path, api, perform } = useTenant();
  const { scope, arrival, open } = useObject();
  const navigate = useNavigate();
  const lock = useListLock(table);
  const elsewhere = useElsewhere();
  const locked = Boolean(lock);
  const valueGroups = useValueGroups({ table, values });
  const users = listUsers(scope, list.key);
  const { typed, draft: labels, setTyped, sends, keeps } = useTyped<Labels>(list.labels);
  const [done, setDone] = useState(arrival.notice ?? null);
  const [deleting, setDeleting] = useDeleting();
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(typed !== null, toSave);
  const goTo = useArrivals(leaving.leave);
  useNamedElsewhere(list.labels, (labels) => setTyped((now) => now && labels(now)));
  const url = `/schemas/lists/${list.key}`;
  const save = useSchemaChange(
    (input: ValueListUpdate) => {
      sends(input.labels);
      return perform(form.action, "PUT", url, input);
    },
    () => {
      setDone(keeps() ? t.objects.saved : null);
    },
  );
  const remove = useSchemaChange(async () => {
    await api("DELETE", url);
    // Before the lists are read again: this one is not there any more.
    leaving.release();
    goTo(pathTo(scope.main.object), { notice: t.objects.listDeleted(named(list.labels)) });
  });

  /** Its link if the diagram shows it, or else the field itself. */
  function openUser({ field, table: from }: FieldUser) {
    if (scope.links.some(({ key }) => key === field.id)) open({ kind: "link", link: field.id });
    else if (from) {
      const place = { kind: "field", table: from.key, field: field.id } as const;
      void navigate(path(pathTo(from.object, place)));
    }
  }
  const properties: Property[] = [
    ...form.parameters.map((one) => propertyOf(one, locked)),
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
        form={toSave}
        subject={table.key}
        kind={t.objects.list}
        title={named(list.labels)}
        lock={elsewhere ? t.objects.changeInCopy : lock}
        done={done}
        groups={[
          ...form.groups.map(groupOf),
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
              <SaveButton changed={typed !== null} busy={save.isPending} locked={locked} />
              <Button
                writes
                locked={locked}
                onClick={() => open({ kind: "newValue", table: table.key, parent: null })}
              >
                {t.objects.addValue}
              </Button>
              {users.length === 0 && (
                <Button danger locked={locked} onClick={() => setDeleting(true)}>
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

/** One of its actions, as the server tells them. Each is only offered where it has it. */
const actionOf = ({ actions }: ListValueDetail, key: ModuleAction) =>
  actions.find((action) => action.key === key)!;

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
  const { tenant, perform } = useTenant();
  const { arrival, open } = useObject();
  const lock = useListLock(table);
  const uses = useUses(table);
  const locked = Boolean(lock);
  const { path: list, tree } = table.values!;
  // The highest one that contains it and was withdrawn: it brings back what it contains.
  const above = pathOf(values, value.id).find(({ id, archived_at }) => archived_at && id !== value.id);
  const withdrawn = isWithdrawn(values, value.id);
  const frozen = locked || withdrawn;
  const siblings = activeChildrenOf(values, value.parent_id);
  // What the CRM has a type for always needs one of them.
  const last = !tree && !isOwn(table) && !withdrawn && siblings.length === 1;

  const saved: Draft = {
    labels: value.labels,
    parent: value.parent_id,
    after: placeAmong(siblings, value.id),
  };
  const { typed, draft, setTyped, sends, keeps } = useTyped(saved);
  const [done, setDone] = useState(arrival.notice ?? null);
  const [withdrawing, setWithdrawing] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(typed !== null, toSave);
  const url = `${list}/${value.id}`;
  const save = useValueChange(
    list,
    async (sent: Draft) => {
      sends(sent);
      const update = actionOf(value, "update");
      const moved = sent.parent !== saved.parent;
      if (sent.labels !== saved.labels || moved) await perform(update, "PUT", url, updateOf(sent));
      const others = activeChildrenOf(values, sent.parent);
      // The server puts it after its new siblings.
      if (sent.after !== (moved ? placeAmong(others) : saved.after)) {
        const ids = reordered(others, value.id, sent.after);
        await perform(update, "PUT", `${list}/order`, orderOf(ids, sent));
      }
    },
    () => {
      setDone(keeps() ? t.objects.saved : null);
    },
  );
  const withdraw = useValueChange(
    list,
    () => {
      const action = actionOf(value, "withdraw");
      return perform(action, "POST", `${url}/archive`);
    },
    () => {
      setTyped(null);
      setWithdrawing(false);
      setDone(t.objects.valueWithdrawn(named(value.labels)));
    },
  );
  const putBack = useValueChange(
    list,
    () => {
      const action = actionOf(value, "put_back");
      return perform(action, "POST", `${url}/restore`);
    },
    () => setDone(t.objects.valuePutBack(named(value.labels))),
  );
  const records = uses.records(value, "count");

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
  return (
    <>
      <Grid
        form={toSave}
        subject={value.id}
        kind={
          withdrawn
            ? t.objects.withdrawnValueOf(ownName(table.names))
            : t.objects.valueOf(ownName(table.names))
        }
        title={named(value.labels)}
        {...(withdrawn && { about: whyWithdrawn(value, above) })}
        lock={lock}
        done={done}
        groups={groups}
        properties={properties}
        values={{
          ...draftValues(draft),
          key: value.key,
          list: ownName(table.names),
          uses:
            withdrawn && records && records.count > 0
              ? t.objects.stillHave(records.text, records.count)
              : uses.detail(value),
        }}
        onChange={(key, entered) => {
          setTyped(changed(draft, values, key, entered, value.id));
          setDone(null);
        }}
        errors={errorsOf(save.error, properties)}
        {...(!frozen && { onSubmit: () => !save.isPending && save.mutate(draft) })}
        footer={
          <>
            <OtherError error={save.error ?? putBack.error} properties={properties} />
            {last && <p className="help">{t.objects.keepOne}</p>}
            {above ? (
              <Button
                primary
                onClick={() => open({ kind: "value", table: table.key, value: above.id })}
              >
                {t.objects.open(named(above.labels))}
              </Button>
            ) : withdrawn ? (
              <Button
                writes
                primary
                locked={locked}
                busy={putBack.isPending}
                onClick={() => putBack.mutate(undefined)}
              >
                {t.objects.putBack}
              </Button>
            ) : (
              <>
                <SaveButton changed={typed !== null} busy={save.isPending} locked={locked} />
                {tree && (
                  <Button
                    writes
                    locked={locked}
                    onClick={() => open({ kind: "newValue", table: table.key, parent: value.id })}
                  >
                    {t.objects.addValueIn(named(value.labels))}
                  </Button>
                )}
                <Button writes locked={locked} idle={last} onClick={() => setWithdrawing(true)}>
                  {t.objects.withdraw}
                </Button>
              </>
            )}
          </>
        }
      />
      {withdrawing && (
        <Withdrawal
          {...{ table, values, value }}
          error={withdraw.error}
          busy={withdraw.isPending}
          onConfirm={() => withdraw.mutate(undefined)}
          onClose={() => setWithdrawing(false)}
        />
      )}
      {leaving.dialog}
    </>
  );
}

/** « Retirée le 30 décembre par Claire Morvan. » `above`: the one it went with. */
function whyWithdrawn(value: ListValueDetail, above: ListValueDetail | undefined): string {
  const alone =
    value.archived_at && t.objects.withdrawnOn(dayOf(value.archived_at), value.archived_by);
  if (!above) return alone ?? "";
  const name = named(above.labels);
  // Withdrawn by itself before, it stays so when the other comes back.
  const then = alone ? t.objects.comesBackAfter(name) : t.objects.comesBackWith(name);
  return [alone, t.objects.inWithdrawn(name), then].filter(Boolean).join(" ");
}

/** How many names are told. */
const TOLD = 5;

/** Asks before a value is withdrawn, telling the records that have it. */
function Withdrawal({
  table,
  values,
  value,
  error,
  busy,
  onConfirm,
  onClose,
}: ListProps & {
  value: ListValueDetail;
  error: unknown;
  busy: boolean;
  onConfirm: () => void;
  onClose: () => void;
}) {
  const uses = useUses(table);
  const name = named(value.labels);
  const parts = activeBranch(values, value.id).map(({ labels }) => t.records.quoted(named(labels)));
  const told = parts.length > TOLD ? parts.slice(0, TOLD - 1) : parts;
  const others = parts.length - told.length;
  const records = uses.records(value, parts.length > 0 ? "with_parts" : "count");
  return (
    <Dialog title={t.objects.withdrawing(name)} onClose={onClose}>
      <p>
        {t.objects.offeredNoMore}{" "}
        {parts.length > 0 &&
          t.objects.partsToo(list([...told, ...(others > 0 ? [t.objects.others(others)] : [])]))}
      </p>
      {records ? (
        <p>
          {records.count === 0
            ? t.objects.onNoRecord
            : parts.length > 0
              ? t.objects.partsKeptOn(records.text)
              : t.objects.keptOn(records.text, records.count)}
        </p>
      ) : (
        !uses.error && <Loading />
      )}
      {parts.length > 0 && <p>{t.objects.partsBack(name)}</p>}
      <ErrorNote error={error ?? uses.error} />
      <div className="row">
        <Button primary busy={busy} idle={!records} onClick={onConfirm}>
          {t.objects.withdraw}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}

/** A value to add to a list. `parent`: the one that it is a part of. */
export function NewValueGrid({ table, values, parent }: ListProps & { parent: string | null }) {
  const { tenant, api, perform } = useTenant();
  const { open } = useObject();
  const uses = useUses(table);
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
  /** What was just done, and how many times: the next value is another subject. */
  const [done, setDone] = useState<{ count: number; notice: string | null }>({
    count: 0,
    notice: null,
  });
  const taken = values.map((value) => value.key);
  const key = typedKey ?? keyOf(draft.labels, taken, valueKeyFor);
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(touched, toSave);
  /** Ready for the next one, right after it. */
  const next = (notice: string, after: Draft["after"] | undefined) => {
    setDraft((now) => ({ ...now, labels: {}, ...(after && { after }) }));
    setTypedKey(null);
    setTouched(false);
    setDone(({ count }) => ({ count: count + 1, notice }));
  };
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
    ({ id, labels }) => next(t.objects.valueCreated(named(labels)), id),
  );
  const reason = add.error instanceof ApiError ? add.error.reason : null;
  // The one that was withdrawn is put back rather than made twice.
  const known =
    reason?.reason === "value_exists" && values.find(({ id }) => id === reason.withdrawn);
  const still = known && uses.records(known, "count");
  const putBack = useValueChange(
    list,
    async (known: ListValueDetail) => {
      const action = actionOf(known, "put_back");
      await perform(action, "POST", `${list}/${known.id}/restore`);
      return known;
    },
    (known) => {
      add.reset();
      next(t.objects.valuePutBack(named(known.labels)), undefined);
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
        form={toSave}
        subject={`new ${done.count}`}
        making
        done={done.notice}
        kind={ownName(table.names)}
        title={t.objects.newValue}
        lock={lock}
        warning={
          known &&
          [
            t.objects.valueWithdrawn(named(known.labels)),
            still && still.count > 0 && `${t.objects.stillHave(still.text, still.count)}.`,
          ]
            .filter(Boolean)
            .join(" ")
        }
        groups={[{ key: "general", label: t.objects.general }, ...newTranslations(tenant)]}
        properties={properties}
        values={{ ...draftValues(draft), key }}
        onChange={(property, entered) => {
          // Emptied, it follows the name again.
          if (property === "key") setTypedKey(String(entered ?? "") || null);
          else setDraft(changed(draft, values, property, entered));
          setTouched(true);
          setDone((before) => ({ ...before, notice: null }));
          if (add.error) add.reset();
        }}
        errors={errorsOf(add.error, properties)}
        onSubmit={() => !add.isPending && !locked && add.mutate(draft)}
        footer={
          <>
            <OtherError error={putBack.error ?? add.error} properties={properties} />
            {!known ? (
              <Button type="submit" primary locked={locked} busy={add.isPending}>
                {t.common.add}
              </Button>
            ) : pathOf(values, known.id).some((one) => one.archived_at && one !== known) ? (
              // It only comes back with the one that contains it.
              <Button
                primary
                onClick={() => open({ kind: "value", table: table.key, value: known.id })}
              >
                {t.objects.open(named(known.labels))}
              </Button>
            ) : (
              <Button
                writes
                primary
                locked={locked}
                busy={putBack.isPending}
                onClick={() => putBack.mutate(known)}
              >
                {t.objects.putBackThis(named(known.labels))}
              </Button>
            )}
            <Button
              onClick={() =>
                open(
                  parent
                    ? { kind: "value", table: table.key, value: parent }
                    : { kind: "table", table: table.key },
                )
              }
            >
              {t.common.close}
            </Button>
          </>
        }
      />
      {leaving.dialog}
    </>
  );
}
