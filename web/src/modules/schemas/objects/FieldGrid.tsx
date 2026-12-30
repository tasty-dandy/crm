import { useState } from "react";
import type { Field } from "../../../api/types/Field.ts";
import type { FieldInput } from "../../../api/types/FieldInput.ts";
import type { FieldType } from "../../../api/types/FieldType.ts";
import type { Labels } from "../../../api/types/Labels.ts";
import type { NativeField } from "../../../api/types/NativeField.ts";
import type { Schema } from "../../../api/types/Schema.ts";
import type { StructureLink } from "../../../api/types/StructureLink.ts";
import type { StructureTable } from "../../../api/types/StructureTable.ts";
import { languagesOf } from "../../../core/languages.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import type { Group, Property, Value } from "../../../property-grid/index.ts";
import { Button, useUnsavedChanges } from "../../../ui/controls.tsx";
import { keyFor, listKeyFor } from "../keys.ts";
import { useLists, useSchemaChange } from "../queries.ts";
import { typeOptions } from "../types.ts";
import { activeOnly, listOf, nestedFields } from "../values.ts";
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
  useFieldLock,
} from "./Grid.tsx";
import {
  addedType,
  countOf,
  groupOf,
  linkName,
  listsLeftBy,
  nativeType,
  schemaOf,
  tableOf,
} from "./model.ts";
import { englishName, keyOf, namesToSend } from "./naming.ts";
import { placeAmong, placeOptions, reordered } from "./order.ts";
import { pathTo, type Place } from "./place.ts";
import { useFieldCounts } from "./queries.ts";
import { type Arrival, useObject } from "./scope.ts";

/** A field of the CRM: there is nothing to change. */
export function NativeFieldGrid({
  table,
  field,
  link,
}: {
  table: StructureTable;
  field: NativeField;
  link: StructureLink | undefined;
}) {
  const { scope, open } = useObject();
  const readOnly = { readOnly: true, type: "text" } as const;
  const properties: Property[] = [
    { ...readOnly, key: "key", label: t.objects.key, group: "general" },
    { ...readOnly, key: "type", label: t.common.type, group: "general" },
    {
      ...readOnly,
      key: "table",
      label: t.objects.table,
      group: "general",
      onOpen: () => open({ kind: "table", table: table.key }),
    },
    { ...readOnly, key: "required", label: t.common.required, group: "entry", type: "boolean" },
  ];
  if (link) {
    properties.splice(3, 0, {
      ...readOnly,
      key: "link",
      label: t.objects.link,
      group: "general",
      onOpen: () => open({ kind: "link", link: link.key }),
    });
  }
  return (
    <Grid
      subject={`${table.key} ${field.key}`}
      kind={t.objects.nativeField}
      title={ownName(field.names)}
      groups={[
        { key: "general", label: t.objects.general },
        { key: "entry", label: t.objects.entry },
      ]}
      properties={properties}
      values={{
        key: field.key,
        type: nativeType(field),
        table: ownName(table.names),
        link: link ? linkName(scope, link) : null,
        required: field.required,
      }}
    />
  );
}

/** What can be changed in a field that exists. */
interface Draft {
  labels: Labels;
  required: boolean;
  multiple: boolean;
  /** What comes before it. */
  after: string;
}

/** One value of a list, or several. */
const answersProperty = (readOnly: boolean): Property => ({
  key: "multiple",
  label: t.objects.answers,
  group: "general",
  type: "segmented",
  choices: [
    { value: ONE, label: t.objects.oneAnswer },
    { value: SEVERAL, label: t.objects.severalAnswers },
  ],
  required: true,
  readOnly,
  help: t.objects.answersHelp,
});
const ONE = "one";
const SEVERAL = "several";
const answersOf = (multiple: boolean) => (multiple ? SEVERAL : ONE);

/** A field added by the tenant. */
export function AddedFieldGrid({
  table,
  field,
  used,
}: {
  table: StructureTable;
  field: Field;
  /** At least one record has a value for it. */
  used: boolean;
}) {
  const { tenant, production, api, can } = useTenant();
  const { scope, arrival, open } = useObject();
  const { schemas } = scope;
  const lock = useFieldLock();
  const locked = Boolean(lock);
  const archived = field.archived_at !== null;
  const frozen = locked || archived;
  const group = groupOf(scope, field);
  const siblings = activeOnly(schemas.find(({ id }) => id === field.schema_id)!.fields);
  const counts = useFieldCounts(table.target, can(table.read)).data;
  const count = counts?.[field.id];
  const list = listOf(field, schemas);

  const saved: Draft = {
    labels: field.labels,
    required: field.required,
    multiple: field.multiple,
    after: placeAmong(siblings, field.id),
  };
  const [typed, setTyped] = useState<Draft | null>(null);
  const [done, setDone] = useState(arrival.notice ?? null);
  const [deleting, setDeleting] = useState(false);
  const draft = typed ?? saved;
  const leaving = useUnsavedChanges(typed !== null);
  function change(changes: Partial<Draft>) {
    setTyped({ ...draft, ...changes });
    setDone(null);
  }

  const url = `/schemas/${field.schema_id}/fields/${field.id}`;
  const save = useSchemaChange(
    async ({ labels, required, multiple, after }: Draft) => {
      if (
        labels !== saved.labels ||
        required !== saved.required ||
        multiple !== saved.multiple
      ) {
        const { position } = field;
        await api("PUT", url, { labels, required, multiple, position });
      }
      if (after !== saved.after) {
        const fields = reordered(siblings, field.id, after);
        await api("PUT", `/schemas/${field.schema_id}/order`, { fields });
      }
    },
    () => {
      setTyped(null);
      setDone(t.objects.saved);
    },
  );
  const setArchived = useSchemaChange(
    (to: "archive" | "restore") => api("POST", `${url}/${to}`),
    () => {
      setTyped(null);
      setDone(null);
    },
  );
  const home: Place = group
    ? { kind: "field", table: table.key, field: group.id }
    : { kind: "table", table: table.key };
  const { object } = scope.main;
  const goTo = useArrivals(leaving.leave);
  const remove = useSchemaChange(async () => {
    await api("DELETE", url);
    // Before the fields are read again: this one is not there any more.
    leaving.release();
    const left = listsLeftBy(scope, field).map(({ labels }) =>
      t.objects.listKept(named(labels), (production ?? tenant).name),
    );
    goTo(pathTo(object, home), {
      notice: [t.objects.fieldDeleted(named(field.labels)), ...left].join(" "),
    });
  });

  const properties: Property[] = [
    ...nameProperties(tenant, frozen),
    { key: "key", label: t.objects.key, group: "general", type: "text", readOnly: true },
    { key: "type", label: t.common.type, group: "general", type: "text", readOnly: true },
    ...(list
      ? [
          {
            key: "list",
            label: t.objects.kinds.value,
            group: "general",
            type: "text",
            readOnly: true,
            // Not everybody can read those of the CRM.
            ...((list.own || tableOf(scope, list.key)) && {
              onOpen: () => open({ kind: "table", table: list.key }),
            }),
          } as const,
          answersProperty(frozen),
        ]
      : []),
    {
      key: "home",
      label: group ? t.objects.group : t.objects.table,
      group: "general",
      type: "text",
      readOnly: true,
      onOpen: () => open(home),
    },
    ...(archived
      ? []
      : [
          {
            key: "after",
            label: t.objects.place,
            group: "general",
            type: "choice",
            choices: placeOptions(siblings, field.id),
            required: true,
            readOnly: frozen,
          } as const,
        ]),
    {
      key: "required",
      label: t.common.required,
      group: "entry",
      type: "boolean",
      required: true,
      readOnly: frozen,
    },
    ...(field.type === "list"
      ? []
      : [
          {
            key: "multiple",
            label: t.objects.several,
            group: "entry",
            type: "boolean",
            required: true,
            readOnly: frozen,
            help: field.type === "object" ? t.schemas.repeatable : t.schemas.several,
          } as const,
        ]),
    { key: "count", label: t.objects.filledOn, group: "usage", type: "text", readOnly: true },
  ];
  const nested = nestedFields(field, schemas);
  const rowsFor = (fields: Field[]) => ({
    items: fields.map(({ id, labels, type }) => ({
      key: id,
      label: named(labels),
      detail: addedType(type),
    })),
    empty: t.objects.noField,
    onOpen: (id: string) => open({ kind: "field", table: table.key, field: id }),
  });
  const own = activeOnly(nested);
  const old = nested.filter((one) => one.archived_at);
  const groups: Group[] = [
    { key: "general", label: t.objects.general },
    ...(field.type === "object"
      ? [{ key: "own", label: t.objects.itsFields(String(own.length)), rows: rowsFor(own) }]
      : []),
    ...translations(tenant),
    { key: "entry", label: t.objects.entry },
    ...(old.length > 0
      ? [{ key: "old", label: t.objects.archivedFields, rows: rowsFor(old) }]
      : []),
    { key: "usage", label: t.objects.usage },
  ];
  const onChange = (key: string, value: Value) => {
    const labels = renamed(draft.labels, key, value);
    if (labels) change({ labels });
    else if (key === "required") change({ required: value === true });
    else if (key === "multiple") change({ multiple: value === true || value === SEVERAL });
    else if (key === "after") change({ after: String(value) });
  };
  const deleteButton = !used && (
    <Button locked={locked} onClick={() => setDeleting(true)}>
      {t.common.delete}
    </Button>
  );
  return (
    <>
      <Grid
        subject={field.id}
        kind={t.objects.addedBy(tenant.name)}
        title={named(field.labels)}
        lock={lock}
        warning={archived ? t.objects.fieldArchived : undefined}
        done={done}
        groups={groups}
        properties={properties}
        values={{
          ...nameValues(draft.labels),
          key: field.key,
          type: t.schemas.types[field.type],
          home: group ? named(group.labels) : ownName(table.names),
          after: draft.after,
          required: draft.required,
          multiple: list ? answersOf(draft.multiple) : draft.multiple,
          list: list ? named(list.labels) : null,
          count:
            count !== undefined
              ? countOf(count, table)
              : used
                ? t.objects.somewhere
                : t.objects.nowhere,
        }}
        onChange={onChange}
        errors={errorsOf(save.error, properties)}
        {...(!frozen && {
          onSubmit: () => {
            if (!save.isPending) save.mutate(draft);
          },
        })}
        footer={
          <>
            <OtherError
              error={save.error ?? setArchived.error}
              properties={properties}
            />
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
                {field.type === "object" && (
                  <Button
                    writes
                    locked={locked}
                    onClick={() => open({ kind: "newField", table: table.key, group: field.id })}
                  >
                    {t.objects.addField}
                  </Button>
                )}
                {deleteButton || (
                  <Button
                    writes
                    locked={locked}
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
          name={named(field.labels)}
          what={t.objects.deleteField}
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
          {t.objects.fieldUnused}
          {field.type === "object" && ` ${t.schemas.groupDeletedToo}`}
        </Deletion>
      )}
      {leaving.dialog}
    </>
  );
}

/** Not the key of a list. */
const NEW_LIST = "+";
/** Of its names and its key, in the words of the server. */
const LIST_LABELS = "new_list.labels.";
const LIST_KEY = "new_list.key";

/** A field to add to a table, or to a group of fields. */
export function NewFieldGrid({
  table,
  group,
}: {
  table: StructureTable;
  group: Field | undefined;
}) {
  const { tenant, api } = useTenant();
  const { scope } = useObject();
  const lock = useFieldLock();
  const locked = Boolean(lock);
  const schema = group
    ? scope.schemas.find(({ id }) => id === group.nested_schema_id)
    : schemaOf(scope, table);
  const siblings = activeOnly(schema?.fields ?? []);
  const last = placeAmong(siblings);
  const [draft, setDraft] = useState(() => ({
    labels: {} as Labels,
    type: "text" as FieldType,
    multiple: false,
    required: false,
    /** Key of a list, or `NEW_LIST`. Empty until someone chooses. */
    list: "",
    listLabels: {} as Labels,
    tree: false,
    after: last,
  }));
  const [changed, setChanged] = useState(false);
  const change = (changes: Partial<typeof draft>) => {
    setDraft({ ...draft, ...changes });
    setChanged(true);
  };
  const isList = draft.type === "list";
  const newList = isList && draft.list === NEW_LIST;
  const lists = useLists().data;
  const leaving = useUnsavedChanges(changed);
  const goTo = useArrivals(leaving.leave);
  const reference = languagesOf(tenant)[0];
  const key = keyOf(draft.labels, schema?.fields.map((field) => field.key) ?? [], keyFor);
  const listKey = keyOf(draft.listLabels, lists?.map((list) => list.key) ?? [], listKeyFor);
  const { object } = scope.main;
  const add = useSchemaChange(
    async (entered: typeof draft) => {
      // First the names, before anything is made.
      const input: FieldInput = {
        key,
        labels: namesToSend(tenant, entered.labels, LABELS),
        type: entered.type,
        multiple: entered.multiple,
        required: entered.required,
        list: isList && !newList ? entered.list || null : null,
        new_list: newList
          ? {
              ...(listKey && { key: listKey }),
              labels: namesToSend(tenant, entered.listLabels, LIST_LABELS),
              tree: entered.tree,
            }
          : null,
        nested_schema_id: null,
        position: null,
      };
      const id =
        schema?.id ?? (await api<Schema>("PUT", `/schemas/tables/${table.target}`)).id;
      const field = await api<Field>("POST", `/schemas/${id}/fields`, input);
      if (draft.after !== last) {
        const fields = reordered(siblings, field.id, draft.after);
        await api("PUT", `/schemas/${id}/order`, { fields });
      }
      return field;
    },
    (field) => {
      leaving.release();
      if (newList) {
        goTo(pathTo(object, { kind: "table", table: field.list! }), {
          notice: t.objects.listCreated,
        });
        return;
      }
      goTo(pathTo(object, { kind: "field", table: table.key, field: field.id }), {
        notice: t.objects.fieldCreated(named(field.labels)),
      });
    },
  );
  const properties: Property[] = [
    ...newNameProperties(tenant, locked, t.schemas.example),
    { key: "key", label: t.objects.key, group: "general", type: "text", readOnly: true },
    {
      key: "type",
      label: t.common.type,
      group: "general",
      type: "choice",
      choices: typeOptions(),
      required: true,
      readOnly: locked,
      help: draft.type === "object" ? t.schemas.groupExample : t.schemas.typeHelp,
    },
    ...(isList ? listProperties() : []),
    {
      key: "after",
      label: t.objects.place,
      group: "general",
      type: "choice",
      choices: placeOptions(siblings),
      required: true,
      readOnly: locked,
    },
    {
      key: "required",
      label: t.common.required,
      group: "entry",
      type: "boolean",
      required: true,
      readOnly: locked,
    },
    ...(isList
      ? []
      : [
          {
            key: "multiple",
            label: t.objects.several,
            group: "entry",
            type: "boolean",
            required: true,
            readOnly: locked,
            help: draft.type === "object" ? t.schemas.repeatable : t.schemas.several,
          } as const,
        ]),
  ];
  function listProperties(): Property[] {
    const common = { group: "general", required: true, readOnly: locked } as const;
    return [
      {
        ...common,
        key: "list",
        label: t.objects.kinds.value,
        type: "choice",
        choices: [
          ...(lists ?? []).map(({ key, labels }) => ({ value: key, label: named(labels) })),
          { value: NEW_LIST, label: `＋ ${t.objects.newList}` },
        ],
      },
      ...(newList
        ? [
            {
              ...common,
              key: LIST_LABELS + reference,
              label: t.objects.listName,
              type: "text",
              help: t.objects.listExample,
            } as const,
            ...englishName(tenant, locked, LIST_LABELS, t.objects.englishListName),
            { ...common, key: LIST_KEY, label: t.objects.listKey, type: "text", readOnly: true } as const,
            {
              ...common,
              key: "tree",
              label: t.objects.tree,
              type: "boolean",
              help: t.objects.treeHelp,
            } as const,
          ]
        : []),
      answersProperty(locked),
    ];
  }
  return (
    <>
      <Grid
        subject="new"
        kind={group ? named(group.labels) : ownName(table.names)}
        title={t.objects.newField}
        lock={lock}
        groups={[
          { key: "general", label: t.objects.general },
          ...newTranslations(tenant),
          { key: "entry", label: t.objects.entry },
        ]}
        properties={properties}
        values={{
          ...nameValues(draft.labels),
          key,
          type: draft.type,
          after: draft.after,
          required: draft.required,
          multiple: isList ? answersOf(draft.multiple) : draft.multiple,
          list: draft.list || null,
          ...nameValues(draft.listLabels, LIST_LABELS),
          [LIST_KEY]: listKey,
          tree: draft.tree,
        }}
        onChange={(property, value) => {
          const labels = renamed(draft.labels, property, value);
          const listLabels = renamed(draft.listLabels, property, value, LIST_LABELS);
          if (labels) change({ labels });
          else if (listLabels) change({ listLabels });
          else if (property === "multiple") change({ multiple: value === true || value === SEVERAL });
          else change({ [property]: value });
        }}
        errors={errorsOf(add.error, properties)}
        onSubmit={() => {
          if (!add.isPending && !locked) add.mutate(draft);
        }}
        footer={
          <>
            <OtherError error={add.error} properties={properties} />
            <Button type="submit" primary locked={locked} busy={add.isPending}>
              {t.objects.createField}
            </Button>
            <CancelButton
              to={
                group
                  ? { kind: "field", table: table.key, field: group.id }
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

export function CancelButton({ to }: { to: Place }) {
  const { open } = useObject();
  return <Button onClick={() => open(to)}>{t.common.cancel}</Button>;
}

/** Goes to a page of this object, which tells what was just done. */
export function useArrivals(leave: ReturnType<typeof useUnsavedChanges>["leave"]) {
  const { path } = useTenant();
  return (to: string, arrival: Arrival) => leave(path(to), { state: arrival });
}
