import { useEffect, useRef, useState } from "react";
import { useLocation, useNavigate } from "react-router";
import type { Field } from "../../../api/types/Field.ts";
import type { FieldForm } from "../../../api/types/FieldForm.ts";
import type { FieldFormat } from "../../../api/types/FieldFormat.ts";
import type { FieldInput } from "../../../api/types/FieldInput.ts";
import type { FieldType } from "../../../api/types/FieldType.ts";
import type { FieldUpdate } from "../../../api/types/FieldUpdate.ts";
import type { Usage } from "../../../api/types/Usage.ts";
import { ApiError } from "../../../api/error.ts";
import type { Labels } from "../../../api/types/Labels.ts";
import type { ModuleAction } from "../../../api/types/ModuleAction.ts";
import type { NativeField } from "../../../api/types/NativeField.ts";
import type { PersonalInput } from "../../../api/types/PersonalInput.ts";
import type { SearchableInput } from "../../../api/types/SearchableInput.ts";
import type { Schema } from "../../../api/types/Schema.ts";
import type { StructureLink } from "../../../api/types/StructureLink.ts";
import type { StructureTable } from "../../../api/types/StructureTable.ts";
import { useTenant } from "../../../core/tenant.ts";
import { Uses } from "../../../core/Uses.tsx";
import { t } from "../../../i18n/index.ts";
import { textOf } from "../../../i18n/messages.ts";
import { named, ownName } from "../../../i18n/names.ts";
import type { Reason } from "../../../i18n/words.ts";
import type { Group, Property, Value } from "../../../property-grid/index.ts";
import { Button, Dialog, SaveButton, useUnsavedChanges } from "../../../ui/controls.tsx";
import { useTyped } from "../../../ui/typing.ts";
import { keyFor } from "../keys.ts";
import { useNorms, useSchemaChange } from "../queries.ts";
import { firstFormat } from "../types.ts";
import { activeOnly, listOf, nestedFields } from "../values.ts";
import { Asked } from "./Asked.tsx";
import {
  Deletion,
  errorsOf,
  Grid,
  LABELS,
  nameValues,
  OtherError,
  renamed,
  useNamedElsewhere,
} from "./Grid.tsx";
import {
  addedType,
  countOf,
  groupOf,
  linkName,
  listsLeftBy,
  nativeType,
  objectsOf,
  schemaOf,
  tableOf,
  type Scope,
} from "./model.ts";
import { answersProperty, type KindDraft, kindOf, useKind } from "./kind.ts";
import { NO_GUARDS, useLinkGuards, useResumed } from "./linkGuards.ts";
import { keyOf, namesToSend } from "./naming.ts";
import { placeAmong, reordered } from "./order.ts";
import { groupOf as groupAsked, isAsked, propertyOf } from "./parameters.ts";
import {
  type Approval,
  approvalOf,
  approvalToSend,
  approvalValues,
  changedApproval,
  NO_APPROVAL,
  sameApproval,
} from "./approval.ts";
import { leadsToPeople } from "../people.ts";
import {
  BY_HAND,
  changedFilling,
  type Filling,
  fillingFor,
  fillingOf,
  fillingValues,
  sameFilling,
} from "../formula/pieces.ts";
import { asCalculated, replacedBy, Replacing, useFormula } from "./formula.tsx";
import { Marking, numberedBy, useNumbering } from "./numbering.tsx";
import { NO_PEOPLE, peopleToSend, samePeople } from "./people.ts";
import { changedOneRow, NO_ONE_ROW, type OneRow, oneRowOf, oneRowToSend, oneRowValues, sameOneRow } from "./oneRow.ts";
import { changedFileRules, type FileRules, fileRulesFor, fileRulesOf, fileValues, sameFileRules } from "./files.ts";
import { changedMask, type Mask, maskOf, maskValues, NO_MASK, sameMask } from "./mask.ts";
import { pathTo, pathToModule, type Place } from "./place.ts";
import { useTableLock } from "./TableGrid.tsx";
import { useFieldCounts, usePersonalFields, useSearchableFields } from "./queries.ts";
import { useOffRules } from "./offRules.tsx";
import {
  changedRules,
  NEW_NORM,
  NO_RULES,
  normProperty,
  type Rules,
  rulesOf,
  rulesToSend,
  ruleValues,
} from "./rules.ts";
import { type Arrival, useDeleting, useObject } from "./scope.ts";
import { useTry } from "./useTry.ts";

/** A field of the CRM: only what its company says of it can be changed. */
export function NativeFieldGrid({
  table,
  field,
  home,
  link,
}: {
  table: StructureTable;
  field: NativeField;
  /** Key of the table that has it: what a link holds is drawn in another one. */
  home: string;
  link: StructureLink | undefined;
}) {
  const { perform } = useTenant();
  const { scope, open } = useObject();
  // The values of a list say nothing of anyone.
  const known = usePersonalFields().data?.supplied[home]?.[field.key];
  // Nothing to type finds a yes or a no.
  const sought = useSearchableFields().data?.supplied[home]?.[field.key];
  const off = known?.change.off as Reason | null | undefined;
  const byModule = off?.reason === "personal_by_module";
  const tableLock = useTableLock(table);
  const lock = (known && !byModule) || sought ? tableLock : undefined;
  const locked = { personal: Boolean(off || lock), searchable: Boolean(sought?.change.off || lock) };
  const canChange = (known && !locked.personal) || (sought && !locked.searchable);
  const saved = { personal: known?.personal ?? false, searchable: sought?.searchable ?? false };
  const { typed, draft, setTyped, sends, keeps } = useTyped(saved);
  const [done, setDone] = useState<string | null>(null);
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(typed !== null, toSave);
  const save = useSchemaChange(
    async ({ personal, searchable }: typeof saved) => {
      sends({ personal, searchable });
      if (known && personal !== saved.personal) {
        const input: PersonalInput = { personal };
        await perform(known.change, "PUT", `/schemas/personal/${home}/${field.key}`, input);
      }
      if (sought && searchable !== saved.searchable) {
        const input: SearchableInput = { searchable };
        await perform(sought.change, "PUT", `/schemas/searchable/${home}/${field.key}`, input);
      }
    },
    () => {
      setDone(keeps() ? t.objects.saved : null);
    },
  );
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
  if (known) {
    const help = byModule ? textOf(off) : t.schemas.personalHelp;
    properties.push({
      key: "personal",
      label: t.schemas.personal,
      group: "entry",
      type: "boolean",
      required: true,
      readOnly: locked.personal,
      ...(help && { help }),
    });
  }
  if (sought) {
    properties.push({
      key: "searchable",
      label: t.schemas.searchable,
      group: "entry",
      type: "boolean",
      required: true,
      readOnly: locked.searchable,
      help: t.schemas.searchableHelp,
    });
  }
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
    <>
      <Grid
        form={toSave}
        subject={`${table.key} ${field.key}`}
        kind={t.objects.nativeField}
        title={ownName(field.names)}
        lock={lock}
        done={done}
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
          ...draft,
        }}
        onChange={(key, value) => {
          if (key !== "personal" && key !== "searchable") return;
          setTyped((now) => ({ ...(now ?? saved), [key]: value === true }));
          setDone(null);
        }}
        errors={errorsOf(save.error, properties)}
        {...(canChange && {
          onSubmit: () => !save.isPending && save.mutate(draft),
          footer: (
            <>
              <OtherError error={save.error} properties={properties} />
              <SaveButton changed={typed !== null} busy={save.isPending} />
            </>
          ),
        })}
      />
      {leaving.dialog}
    </>
  );
}

/** What is asked of a field, in the order of the server, with what the screen adds to some. */
function propertiesOf(
  { parameters }: FieldForm,
  values: Record<string, Value>,
  locked: boolean,
  more: Record<string, (asked: Property) => Property[]>,
): Property[] {
  return parameters
    .filter((one) => isAsked(one, values))
    .flatMap((one) => {
      const asked = propertyOf(one, locked, values[one.key]);
      return more[one.key]?.(asked) ?? [asked];
    });
}

/** The fields of a table, or of a group, each known by its key. */
const byKey = (fields: Field[]) => fields.map(({ key, labels }) => ({ id: key, labels }));

/** Their ids, with this one after another. */
function movedAfter(fields: Field[], { id, key }: Field, after: string): string[] {
  const ids = new Map(fields.map((one) => [one.key, one.id]));
  return reordered(byKey(fields), key, after).map((one) => ids.get(one) ?? id);
}

/** What can be changed in a field that exists. */
interface Draft extends Rules, Mask, Approval, OneRow, FileRules, KindDraft, Filling {
  labels: Labels;
  required: boolean;
  /** It tells who someone is. */
  personal: boolean;
  /** The search of the whole CRM looks in it. */
  searchable: boolean;
  /** What does not fill it in is known: see `Unfilled`. */
  confirmed?: boolean;
  /** What comes before it. */
  after: string;
}

/** The text of a diagram respects no norm, and is never masked. */
const formatted = (value: Value) => {
  const format = value as FieldFormat;
  return { format, ...(format === "mermaid" && { ...NO_RULES, ...NO_MASK }) };
};

interface AddedProps {
  table: StructureTable;
  field: Field;
  /** At least one record has a value for it. */
  used: boolean;
}

/** A field added by the tenant. */
export const AddedFieldGrid = (props: AddedProps) => (
  <Asked<FieldForm> key={props.field.id} path={`fields/${props.field.id}`}>
    {(form) => <AddedField {...props} form={form} />}
  </Asked>
);

function AddedField({ table, field, used, form }: AddedProps & { form: FieldForm }) {
  const { tenant, production, perform, can } = useTenant();
  const { scope, arrival, open, event } = useObject();
  const { schemas } = scope;
  const lock = useTableLock(table);
  const locked = Boolean(lock);
  const archived = field.archived_at !== null;
  const frozen = locked || archived;
  const group = groupOf(scope, field);
  const siblings = activeOnly(schemas.find(({ id }) => id === field.schema_id)!.fields);
  const counts = useFieldCounts(event ? null : table.target, can(table.read)).data;
  const count = counts?.[field.id];
  const list = listOf(field, schemas);
  const target = objectsOf(scope.structure).find((one) => one.target === field.target);
  const norms = useNorms().data ?? [];
  /** Whatever is said of it here: all that is in a personal group is personal. */
  const { data: known } = usePersonalFields();
  const byGroup = !field.personal && known?.added.includes(field.id) === true;
  const offRules = useOffRules([{ field, table }]);

  const saved: Draft = {
    labels: field.labels,
    required: field.required,
    personal: field.personal,
    searchable: field.searchable,
    ...kindOf(field),
    after: placeAmong(byKey(siblings), field.key),
    ...rulesOf(field),
    ...maskOf(field),
    ...approvalOf(field),
    ...oneRowOf(field),
    ...fileRulesOf(field),
    ...fillingOf(field),
  };
  const place: Place = { kind: "field", table: table.key, field: field.id };
  const returned = useReturned<Draft>();
  const resumed = useResumed<Draft>(place);
  const { typed, draft, setTyped, sends, keeps } = useTyped<Draft>(saved, returned ?? resumed);
  const [done, setDone] = useState(arrival.notice ?? null);
  const [deleting, setDeleting] = useDeleting();
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(typed !== null, toSave);
  function change(changes: Partial<Draft>) {
    // What is pointed at in the diagram comes later than the rest.
    setTyped((now) => ({ ...(now ?? saved), ...changes }));
    setDone(null);
  }
  useNamedElsewhere(field.labels, (labels) =>
    setTyped((now) => now && { ...now, labels: labels(now.labels) }),
  );
  /** Another type would lose the values. */
  const canTurn = !frozen && !used && field.type !== "object";

  const tried = useTry(draft.norm && !frozen ? { norm: draft.norm } : null);
  const kind = useKind({
    table,
    draft,
    change,
    locked: frozen,
    onModules() {
      leaving.release();
      goTo(pathToModule(table.block), {
        typing: { object, place, draft, changed: typed !== null },
      });
    },
  });
  const formula = useFormula({
    target: table.target!,
    field: field.id,
    draft,
    change,
    locked: frozen,
  });
  const numbering = useNumbering({
    target: table.target!,
    field: field.id,
    draft,
    locked: frozen,
    advance: form.actions.find(({ key }) => key === "advance_counter"),
  });
  const guards = useLinkGuards({
    place,
    from: named(draft.labels),
    target: draft.type === "link" && !leadsToPeople(draft) ? draft.target : "",
    group: "entry",
    draft,
    changed: typed !== null,
    change,
    locked: frozen,
    leaving,
  });
  const url = `/schemas/${field.schema_id}/fields/${field.id}`;
  const save = useSchemaChange(
    async (entered: Draft) => {
      const { confirmed: _, ...sent } = entered;
      sends(sent);
      const { labels, required, personal, searchable, multiple, after, ...rules } = entered;
      const turned =
        entered.type !== saved.type ||
        entered.list !== saved.list ||
        entered.target !== saved.target;
      const input: FieldUpdate = {
        labels,
        format: entered.format,
        required,
        personal,
        searchable,
        confirmed: entered.confirmed ?? (entered.opens_known || entered.only_known || false),
        multiple,
        guard: entered.guard,
        search_guard: entered.search_guard,
        ...peopleToSend(entered.type === "link" ? entered.target : "", entered),
        ...(turned && kind.sent(entered)),
        ...rulesToSend(rules),
        ...maskOf(entered),
        ...approvalToSend(entered.type, entered),
        ...oneRowToSend(entered, entered),
        ...fileRulesOf(entered),
        ...(entered.waiting_changes && { waiting_changes: entered.waiting_changes }),
        position: field.position,
        ...asCalculated(entered),
      };
      if (
        turned ||
        labels !== saved.labels ||
        required !== saved.required ||
        personal !== saved.personal ||
        searchable !== saved.searchable ||
        multiple !== saved.multiple ||
        entered.format !== saved.format ||
        rules.guard !== saved.guard ||
        rules.search_guard !== saved.search_guard ||
        rules.norm !== saved.norm ||
        rules.minimum !== saved.minimum ||
        rules.maximum !== saved.maximum ||
        !samePeople(entered, saved) ||
        !sameMask(entered, saved) ||
        !sameApproval(entered, saved) ||
        !sameOneRow(entered, saved) ||
        !sameFileRules(entered, saved) ||
        !sameFilling(entered, saved)
      ) {
        await perform(form.action, "PUT", url, input);
      }
      if (after !== saved.after) {
        const fields = movedAfter(siblings, field, after);
        await perform(form.action, "PUT", `/schemas/${field.schema_id}/order`, { fields });
      }
    },
    () => {
      setDone(keeps() ? t.objects.saved : null);
    },
  );
  /** As the server told it. */
  const actionOf = (key: ModuleAction) => form.actions.find((one) => one.key === key);
  const setArchived = useSchemaChange(
    (to: "archive" | "restore") => {
      const action = actionOf(to)!;
      return perform(action, "POST", `${url}/${to}`);
    },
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
    const action = actionOf("delete")!;
    await perform(action, "DELETE", url);
    // Before the fields are read again: this one is not there any more.
    leaving.release();
    const left = listsLeftBy(scope, field).map(({ labels }) =>
      t.objects.listKept(named(labels)),
    );
    goTo(pathTo(object, home), {
      notice: [t.objects.fieldDeleted(named(field.labels)), ...left].join(" "),
    });
  });

  const unfilled = unfilledBy(save.error);
  const unmasking = isUnmasking(save.error);
  const replaced = replacedBy(save.error);
  const toNumber = numberedBy(save.error);
  const values: Record<string, Value> = {
    ...nameValues(draft.labels),
    key: field.key,
    type: draft.type,
    format: draft.format,
    ...kind.values,
    ...guards.values,
    home: group ? named(group.labels) : ownName(table.names),
    after: draft.after,
    required: draft.required,
    personal: draft.personal || byGroup,
    searchable: draft.searchable,
    ...ruleValues(draft),
    ...maskValues(draft),
    ...approvalValues(draft),
    ...oneRowValues(draft),
    ...fileValues(draft),
    ...fillingValues(draft),
    ...numbering.values,
    ...tried.values,
    ...(list && draft.type === "list" && { list: named(list.labels) }),
    ...(target && !canTurn && { target: ownName(target.one) }),
    count:
      count !== undefined
        ? countOf(count, table)
        : used
          ? t.objects.somewhere
          : t.objects.nowhere,
  };
  const homeProperty: Property = {
    key: "home",
    label: group ? t.objects.group : event ? t.events.event : t.objects.table,
    group: "general",
    type: "text",
    readOnly: true,
    onOpen: () => open(home),
  };
  /** What it has already opens from here, and is not chosen again. */
  const opened = ({ key, label }: Property, place: Place | false): Property => ({
    key,
    label,
    group: "general",
    type: "text",
    readOnly: true,
    ...(place && { onOpen: () => open(place) }),
  });
  const properties: Property[] = [
    ...propertiesOf(form, values, frozen, {
      list: (asked) =>
        list && draft.type === field.type
          ? [
              // Not everybody can read those of the CRM.
              opened(
                asked,
                (list.own || tableOf(scope, list.key) !== undefined) && {
                  kind: "table",
                  table: list.key,
                },
              ),
              answersProperty(frozen),
            ]
          : kind.asked.list(asked),
      target: (asked) =>
        target && !canTurn
          ? [opened(asked, { kind: "table", table: target.key })]
          : kind.asked.target(asked),
      after: (asked) => [homeProperty, asked],
      ...formula.asked,
      ...numbering.asked,
      // With the list, for one of its values.
      multiple: (asked) => (draft.type === "list" ? [] : [asked]),
      guard: () => guards.properties.filter(({ key }) => key === "guard"),
      search_guard: () => guards.properties.filter(({ key }) => key === "search_guard"),
      norm: (asked) => [
        normProperty(asked, {
          norms,
          norm: draft.norm,
          name: (production ?? tenant).name,
          onOpen: (norm) => open({ kind: "norm", norm }),
        }),
      ],
    }),
    // It has no place any more.
    ...(archived ? [homeProperty] : []),
    ...tried.properties,
    ...(event
      ? []
      : [
          {
            key: "count",
            label: t.objects.filledOn,
            group: "usage",
            type: "text",
            readOnly: true,
          } as const,
        ]),
  ];
  const nested = nestedFields(field, schemas);
  const rowsFor = (fields: Field[]) => ({
    items: fields.map((one) => ({
      key: one.id,
      label: named(one.labels),
      detail: addedType(scope, one),
    })),
    empty: t.objects.noField,
    onOpen: (id: string) => open({ kind: "field", table: table.key, field: id }),
  });
  const own = activeOnly(nested);
  const old = nested.filter((one) => one.archived_at);
  const [general, ...others] = form.groups.map(groupAsked);
  const groups: Group[] = [
    general!,
    ...(field.type === "object"
      ? [{ key: "own", label: t.objects.itsFields(String(own.length)), rows: rowsFor(own) }]
      : []),
    ...others,
    ...numbering.groups,
    ...tried.groups,
    ...(old.length > 0
      ? [{ key: "old", label: t.objects.archivedFields, rows: rowsFor(old) }]
      : []),
    ...(event ? [] : [{ key: "usage", label: t.objects.usage }]),
  ];
  const onChange = (key: string, value: Value) => {
    if (tried.onChange(key, value)) return;
    if (key === "norm" && value === NEW_NORM) {
      leaving.release();
      goTo(pathTo(object, { kind: "newNorm" }), {
        typing: { object, place, draft, changed: typed !== null },
      });
      return;
    }
    const labels = renamed(draft.labels, key, value);
    const rules = changedRules(draft.type, draft, key, value);
    const mask =
      changedMask(draft, key, value) ??
      changedApproval(draft, key, value) ??
      changedOneRow(key, value) ??
      changedFileRules(draft, key, value) ??
      changedFilling(draft, key, value);
    if (labels) change({ labels });
    else if (mask) change(mask);
    else if (rules) change(rules);
    else if (key === "required") change({ required: value === true });
    else if (key === "personal") change({ personal: value === true });
    else if (key === "searchable") change({ searchable: value === true });
    else if (key === "after") change({ after: String(value) });
    else if (key === "type") {
      // What is asked of a text means nothing for a date. Back to its own, it is as it was.
      const type = value as FieldType;
      change(
        type === field.type
          ? { ...kindOf(field), ...rulesOf(field), ...maskOf(field), ...fileRulesOf(field) }
          : { type, format: firstFormat(type), multiple: false, ...fillingFor(type, draft), ...fileRulesFor(type), ...NO_RULES, ...NO_MASK, ...NO_GUARDS, ...NO_PEOPLE },
      );
    } else if (key === "format") change(formatted(value));
    else kind.onChange(key, value);
  };
  const deleteButton = !used && (
    <Button danger locked={locked} onClick={() => setDeleting(true)}>
      {t.common.delete}
    </Button>
  );
  return (
    <>
      <Grid
        form={toSave}
        subject={field.id}
        kind={t.objects.addedBy(tenant.name)}
        title={named(field.labels)}
        lock={lock}
        warning={archived ? t.objects.fieldArchived : offRules}
        done={done}
        groups={groups}
        properties={properties}
        values={values}
        onChange={onChange}
        errors={unfilled || unmasking || replaced !== null || toNumber !== null ? {} : formula.errorsOf(save.error, properties)}
        {...(!frozen && {
          onSubmit: () => {
            if (!save.isPending) save.mutate(draft);
          },
        })}
        footer={
          <>
            <OtherError
              error={formula.about(save.error) || toNumber !== null ? null : (save.error ?? setArchived.error)}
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
                <SaveButton changed={typed !== null} busy={save.isPending} locked={locked} />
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
      {unfilled && (
        <Unfilled
          by={unfilled}
          busy={save.isPending}
          onConfirm={() => save.mutate({ ...draft, confirmed: true })}
          onClose={save.reset}
        />
      )}
      {unmasking && (
        <Dialog title={t.schemas.masked.unmask} onClose={save.reset}>
          <p>{t.schemas.masked.unmaskHelp}</p>
          <div className="row">
            <Button
              primary
              busy={save.isPending}
              onClick={() => save.mutate({ ...draft, confirmed: true })}
            >
              {t.schemas.masked.unmaskAnyway}
            </Button>
            <Button onClick={save.reset}>{t.common.cancel}</Button>
          </div>
        </Dialog>
      )}
      {replaced !== null && (
        <Replacing
          count={replaced}
          busy={save.isPending}
          onConfirm={() => save.mutate({ ...draft, confirmed: true })}
          onClose={save.reset}
        />
      )}
      {toNumber !== null && (
        <Marking
          name={named(field.labels)}
          count={toNumber}
          busy={save.isPending}
          onConfirm={() => save.mutate({ ...draft, confirmed: true })}
          onClose={save.reset}
        />
      )}
      {numbering.dialog}
      {formula.composer}
      {deleting && (
        <Deletion
          name={named(field.labels)}
          what={t.objects.deleteField}
          error={remove.error}
          busy={remove.isPending}
          onConfirm={() => remove.mutate(undefined)}
          {...(!archived && !event && {
            onArchive: () => {
              setDeleting(false);
              setArchived.mutate("archive");
            },
          })}
          onClose={() => setDeleting(false)}
        >
          {event ? t.events.deleteField : t.objects.fieldUnused}
          {field.type === "object" && ` ${t.schemas.groupDeletedToo}`}
        </Deletion>
      )}
      {leaving.dialog}
    </>
  );
}

interface NewDraft extends Rules, Mask, Approval, OneRow, FileRules, KindDraft, Filling {
  labels: Labels;
  required: boolean;
  confirmed?: boolean;
  after: string;
}

const draftAfter = (after: string, labels: Labels = {}): NewDraft => ({
  labels,
  type: "text",
  format: firstFormat("text"),
  multiple: false,
  required: false,
  list: "",
  listLabels: {},
  tree: false,
  target: "",
  after,
  ...fileRulesFor("text"),
  ...BY_HAND,
  ...NO_RULES,
  ...NO_MASK,
  ...NO_APPROVAL,
  ...NO_ONE_ROW,
  ...NO_GUARDS,
  ...NO_PEOPLE,
});

/** One that is named already, last in its table. */
export const newDraft = (scope: Scope, table: StructureTable, labels: Labels): NewDraft =>
  draftAfter(placeAmong(byKey(activeOnly(schemaOf(scope, table)?.fields ?? []))), labels);

/** Value of the button that stays here, to make the next one. */
const ANOTHER = "another";

interface NewProps {
  table: StructureTable;
  group: Field | undefined;
}

/** A field to add to a table, or to a group of fields. */
export const NewFieldGrid = (props: NewProps) => (
  <Asked<FieldForm>
    path={`tables/${encodeURIComponent(props.table.target!)}/new-field`}
    query={props.group && `?group=${props.group.id}`}
  >
    {(form) => <NewField {...props} form={form} />}
  </Asked>
);

function NewField({ table, group, form }: NewProps & { form: FieldForm }) {
  const { tenant, production, perform } = useTenant();
  const { scope, arrival } = useObject();
  const lock = useTableLock(table);
  const locked = Boolean(lock);
  const schema = group
    ? scope.schemas.find(({ id }) => id === group.nested_schema_id)
    : schemaOf(scope, table);
  const siblings = activeOnly(schema?.fields ?? []);
  const last = placeAmong(byKey(siblings));
  /** Those just made from here, one after the other. */
  const [made, setMade] = useState<string[]>([]);
  const place: Place = { kind: "newField", table: table.key, group: group?.id ?? null };
  const returned = useReturned<NewDraft>();
  const resumed = useResumed<NewDraft>(place);
  const [typed, setTyped] = useState(returned ?? resumed);
  const empty = draftAfter(last);
  const draft = typed ?? empty;
  // What is pointed at in the diagram comes later than the rest.
  const change = (changes: Partial<NewDraft>) =>
    setTyped((now) => ({ ...(now ?? empty), ...changes }));
  const norms = useNorms().data ?? [];
  const tried = useTry(draft.norm && !locked ? { norm: draft.norm } : null);
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(typed !== null, toSave);
  const goTo = useArrivals(leaving.leave);
  const key = keyOf(draft.labels, schema?.fields.map((field) => field.key) ?? [], keyFor);
  const { object } = scope.main;
  const kind = useKind({
    table,
    draft,
    change,
    locked,
    onModules() {
      leaving.release();
      goTo(pathToModule(table.block), {
        typing: { object, place, draft, changed: typed !== null },
      });
    },
  });
  const formula = useFormula({ target: table.target!, field: null, draft, change, locked });
  const numbering = useNumbering({ target: table.target!, field: null, draft, locked });
  const guards = useLinkGuards({
    place,
    from: named(draft.labels) || t.objects.newField,
    target: draft.type === "link" && !leadsToPeople(draft) ? draft.target : "",
    group: "entry",
    draft,
    changed: typed !== null,
    change,
    locked,
    leaving,
  });
  const add = useSchemaChange(
    async ({ entered, another }: { entered: NewDraft; another: boolean }) => {
      // First the names, before anything is made.
      const input: FieldInput = {
        key,
        labels: namesToSend(tenant, entered.labels, LABELS),
        ...kind.sent(entered),
        format: entered.format,
        multiple: entered.multiple,
        required: entered.required,
        confirmed: entered.confirmed ?? false,
        ...rulesToSend(entered),
        ...(entered.masked && maskOf(entered)),
        ...approvalToSend(entered.type, entered),
        ...oneRowToSend(entered, entered),
        ...fileRulesOf(entered),
        nested_schema_id: null,
        position: null,
        ...asCalculated(entered),
      };
      const id =
        schema?.id ??
        (await perform<Schema>(form.action, "PUT", `/schemas/tables/${table.target}`)).id;
      const field = await perform<Field>(form.action, "POST", `/schemas/${id}/fields`, input);
      if (draft.after !== last) {
        const fields = movedAfter(siblings, field, draft.after);
        await perform(form.action, "PUT", `/schemas/${id}/order`, { fields });
      }
      return { field, another };
    },
    ({ field, another }) => {
      if (another) {
        setMade([...made, named(field.labels)]);
        setTyped(null);
        return;
      }
      leaving.release();
      if (kind.newList) {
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
  const unfilled = unfilledBy(add.error);
  const values: Record<string, Value> = {
    ...nameValues(draft.labels),
    key,
    type: draft.type,
    format: draft.format,
    after: draft.after,
    required: draft.required,
    ...ruleValues(draft),
    ...maskValues(draft),
    ...approvalValues(draft),
    ...oneRowValues(draft),
    ...fileValues(draft),
    ...fillingValues(draft),
    ...numbering.values,
    ...tried.values,
    ...kind.values,
    ...guards.values,
  };
  const properties: Property[] = [
    ...propertiesOf(form, values, locked, {
      ...kind.asked,
      ...formula.asked,
      ...numbering.asked,
      // With the list, for one of its values.
      multiple: (asked) => (draft.type === "list" ? [] : [asked]),
      guard: () => guards.properties.filter((one) => one.key === "guard"),
      search_guard: () => guards.properties.filter((one) => one.key === "search_guard"),
      norm: (asked) => [
        normProperty(asked, {
          norms,
          norm: draft.norm,
          name: (production ?? tenant).name,
          onOpen: () => {},
        }),
      ],
    }),
    ...tried.properties,
  ];
  return (
    <>
      <Grid
        form={toSave}
        subject={`new ${made.length}`}
        making
        kind={group ? named(group.labels) : ownName(table.names)}
        title={t.objects.newField}
        lock={lock}
        done={made.length > 0 ? t.objects.fieldCreated(made.at(-1)!) : arrival.notice}
        groups={[...form.groups.map(groupAsked), ...numbering.groups, ...tried.groups]}
        properties={properties}
        values={values}
        onChange={(property, value) => {
          if (tried.onChange(property, value)) return;
          if (property === "norm" && value === NEW_NORM) {
            leaving.release();
            goTo(pathTo(object, { kind: "newNorm" }), {
              typing: { object, place, draft, changed: typed !== null },
            });
            return;
          }
          const labels = renamed(draft.labels, property, value);
          const rules = changedRules(draft.type, draft, property, value);
          const mask =
            changedMask(draft, property, value) ??
            changedApproval(draft, property, value) ??
            changedOneRow(property, value) ??
            changedFileRules(draft, property, value) ??
            changedFilling(draft, property, value);
          if (labels) change({ labels });
          else if (mask) change(mask);
          else if (rules) change(rules);
          // What is asked of a text means nothing for a date.
          else if (property === "type") {
            const type = value as FieldType;
            change({
              type,
              format: firstFormat(type),
              multiple: false,
              ...fillingFor(type, draft),
              ...fileRulesFor(type),
              ...NO_RULES,
              ...NO_MASK,
              ...NO_GUARDS,
              ...NO_PEOPLE,
            });
          }
          else if (property === "format") change(formatted(value));
          else if (!kind.onChange(property, value)) change({ [property]: value });
        }}
        errors={unfilled ? {} : formula.errorsOf(add.error, properties)}
        onSubmit={(by) => {
          if (!add.isPending && !locked) add.mutate({ entered: draft, another: by === ANOTHER });
        }}
        footer={
          <>
            <OtherError error={formula.about(add.error) ? null : add.error} properties={properties} />
            <Button type="submit" primary locked={locked} busy={add.isPending}>
              {t.objects.createField}
            </Button>
            <Button type="submit" value={ANOTHER} locked={locked} busy={add.isPending}>
              {t.objects.createFieldAndAnother}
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
      {unfilled && (
        <Unfilled
          by={unfilled}
          busy={add.isPending}
          onConfirm={() => add.mutate({
              entered: { ...draft, confirmed: true },
              another: add.variables?.another ?? false,
            })}
          onClose={add.reset}
        />
      )}
      {formula.composer}
      {leaving.dialog}
    </>
  );
}

/** What sends an event without a field that is about to be required. */
function unfilledBy(error: unknown): Usage[] | null {
  const reason = error instanceof ApiError ? error.reason : null;
  return reason?.reason === "event_not_filled" ? reason.used_by : null;
}

/** Everybody is about to see the values of a masked field. */
const isUnmasking = (error: unknown) =>
  error instanceof ApiError && error.reason?.reason === "unmasking";

function Unfilled({
  by,
  busy,
  onConfirm,
  onClose,
}: {
  by: Usage[];
  busy: boolean;
  onConfirm: () => void;
  onClose: () => void;
}) {
  return (
    <Dialog title={t.events.unfilledTitle} onClose={onClose}>
      <Uses uses={by} />
      <p>{t.events.unfilledHelp}</p>
      <div className="row">
        <Button primary busy={busy} onClick={onConfirm}>
          {t.events.requireAnyway}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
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

/** What was typed in this field before a norm was made for it. */
function useReturned<Draft>(): Draft | null {
  const { arrival } = useObject();
  const { pathname } = useLocation();
  const navigate = useNavigate();
  const [draft] = useState((arrival.typing?.draft ?? null) as Draft | null);
  useEffect(() => {
    if (!draft) return;
    // Given once: it does not come back with the page, after it is saved.
    const { typing: _, ...rest } = arrival;
    void navigate(pathname, { replace: true, state: rest });
    // oxlint-disable-next-line react/exhaustive-deps
  }, []);
  return draft;
}
