import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useRef, useState } from "react";
import { ApiError } from "../../../api/error.ts";
import type { Action } from "../../../api/types/Action.ts";
import type { DuplicateGroup } from "../../../api/types/DuplicateGroup.ts";
import type { DuplicateRule } from "../../../api/types/DuplicateRule.ts";
import type { DuplicateRuleForm } from "../../../api/types/DuplicateRuleForm.ts";
import type { DuplicateRuleInput } from "../../../api/types/DuplicateRuleInput.ts";
import type { DuplicateRuleUpdate } from "../../../api/types/DuplicateRuleUpdate.ts";
import type { DuplicatesToday } from "../../../api/types/DuplicatesToday.ts";
import type { JsonValue } from "../../../api/types/serde_json/JsonValue.ts";
import type { Labels } from "../../../api/types/Labels.ts";
import type { ModuleAction } from "../../../api/types/ModuleAction.ts";
import type { StructureTable } from "../../../api/types/StructureTable.ts";
import { useCountryName } from "../../../core/countries.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { messageOf } from "../../../i18n/messages.ts";
import { named, ownName } from "../../../i18n/names.ts";
import type { Group, Property, Value } from "../../../property-grid/index.ts";
import {
  Button,
  LoadFailure,
  Loading,
  SaveButton,
  useUnsavedChanges,
} from "../../../ui/controls.tsx";
import { ToRecord } from "../FieldText.tsx";
import { ruleKeyFor } from "../keys.ts";
import { useDuplicateRules, useLists, useSchemaChange } from "../queries.ts";
import { valueText } from "../values.ts";
import { pathName } from "../valueTree.ts";
import { useArrivals } from "./FieldGrid.tsx";
import {
  Deletion,
  errorsOf,
  Grid,
  LABELS,
  nameValues,
  OtherError,
  renamed,
  useFieldLock,
} from "./Grid.tsx";
import { READ_ONLY } from "./ListGrid.tsx";
import { nativeFields, schemaOf } from "./model.ts";
import { keyOf, namesToSend } from "./naming.ts";
import { propertyOf } from "./parameters.ts";
import { pathTo, type Place } from "./place.ts";
import { useObject } from "./scope.ts";
import { linesOf, NO_FIELD, sent, withLine } from "./ruleFields.ts";

/** What can be typed for a rule. A field not chosen yet is empty. */
type Draft = DuplicateRuleUpdate;

const LINE = "fields.";

const valuesOf = ({ labels, fields, loose }: Draft): Record<string, Value> => ({
  ...nameValues(labels),
  ...Object.fromEntries(fields.map((field, index) => [LINE + index, field || null])),
  loose,
  refused: t.duplicates.refused,
});

function changed(draft: Draft, key: string, value: Value): Draft {
  const labels = renamed(draft.labels, key, value);
  if (labels) return { ...draft, labels };
  if (key === "loose") return { ...draft, loose: value === true };
  if (!key.startsWith(LINE)) return draft;
  const line = Number(key.slice(LINE.length));
  return { ...draft, fields: withLine(draft.fields, line, String(value ?? "")) };
}

/** What a rule asks, as the server tells it. */
function useForm(path: string) {
  const { tenant, api } = useTenant();
  const { culture, cultures, settings_locked } = tenant;
  return useQuery({
    queryKey: [tenant.id, "schemas", "form", path, culture, cultures, settings_locked],
    queryFn: () => api<DuplicateRuleForm>("GET", `/schemas/${path}/form`),
  });
}

/** The lines of the grid: one for each field, then what the rule finds today. */
function propertiesOf(
  { parameters }: DuplicateRuleForm,
  { fields, loose }: Draft,
  table: StructureTable,
  locked: boolean,
  add: () => void,
): Property[] {
  const all = parameters.map((one) => propertyOf(one, locked));
  const asked = all.find(({ key }) => key === "fields");
  const choices = asked?.type === "choice" ? asked.choices : [];
  const lines = linesOf(choices, fields, t.duplicates.removeField).map(
    (choices, index): Property => ({
      key: LINE + index,
      label: t.duplicates.field(index + 1),
      group: "fields",
      type: "choice",
      required: true,
      readOnly: locked,
      choices,
      ...(!locked &&
        index === fields.length - 1 && {
          help: t.duplicates.togetherHelp,
          ...(fields.every(Boolean) &&
            fields.length < choices.length && {
              action: { label: t.duplicates.addField, onClick: add },
            }),
        }),
    }),
  );
  return [
    ...all.flatMap((one) =>
      one.key === "fields"
        ? lines
        : one.key === "loose"
          ? [{ ...one, group: "comparison" }]
          : [one],
    ),
    { ...READ_ONLY, key: "refused", label: t.duplicates.ifDuplicate, group: "comparison" },
    ...(locked
      ? []
      : [
          {
            key: "today",
            label: t.duplicates.found,
            group: "today",
            type: "custom",
            render: ({ id }) => (
              <output id={id}>
                <Today table={table} fields={sent(fields)} loose={loose} />
              </output>
            ),
          } satisfies Property,
        ]),
  ];
}

const groupsOf = (properties: Property[]): Group[] =>
  [
    { key: "general", label: t.objects.general },
    { key: "fields", label: t.duplicates.together },
    { key: "comparison", label: t.duplicates.comparison },
    { key: "today", label: t.duplicates.today },
    { key: "translations", label: t.objects.translations },
  ].filter(({ key }) => properties.some(({ group }) => group === key));

/** What the rule finds among the records there are, before it is saved. */
function Today({
  table,
  fields,
  loose,
}: {
  table: StructureTable;
  fields: string[];
  loose: boolean;
}) {
  const { tenant, api } = useTenant();
  const query = new URLSearchParams({ fields: fields.join(","), loose: String(loose) });
  const { data, error } = useQuery({
    queryKey: [tenant.id, "schemas", "duplicates", table.target, fields, loose],
    queryFn: () =>
      api<DuplicatesToday>("GET", `/schemas/tables/${table.target}/duplicate_rules?${query}`),
    enabled: fields.length > 0,
    placeholderData: keepPreviousData,
    // Records change without the settings.
    staleTime: 0,
  });
  if (fields.length === 0) return <span className="pg-help">{t.duplicates.chooseFirst}</span>;
  if (error) return <span className="pg-status pg-status-error">{messageOf(error)}</span>;
  if (!data) return t.common.loading;
  const { records, duplicates } = data;
  if (!duplicates) {
    return <span className="pg-status pg-status-success">{t.duplicates.none(records)}</span>;
  }
  const told = duplicates.groups.reduce((sum, one) => sum + one.records.length + one.hidden, 0);
  return (
    <>
      <span className="pg-status pg-status-error">{t.duplicates.some(duplicates.count)}</span>
      <ul className="stack tight">
        {duplicates.groups.map((group) => (
          <Same key={keyOfGroup(group)} table={table} fields={fields} group={group} />
        ))}
      </ul>
      {told < duplicates.count && <span className="pg-help">{t.duplicates.more}</span>}
      <span className="pg-help">{t.duplicates.correct}</span>
    </>
  );
}

const keyOfGroup = ({ values, records }: DuplicateGroup) =>
  JSON.stringify([values, records.map(({ id }) => id)]);

/** The records that are the same one: what they share, then their names. */
function Same({
  table,
  fields,
  group: { values, records, hidden },
}: {
  table: StructureTable;
  fields: string[];
  group: DuplicateGroup;
}) {
  const text = useText(table);
  const shared = values.map((value, index) => text(fields[index] ?? "", value as JsonValue));
  return (
    <li>
      {shared.length > 0 && (
        <strong>
          {shared.join(", ")}
          {t.common.colon}
        </strong>
      )}
      {records.map(({ target, id, name }, index) => (
        <span key={id}>
          {index > 0 && ", "}
          <ToRecord target={target} id={id}>
            {name}
          </ToRecord>
        </span>
      ))}
      {hidden > 0 && (records.length > 0 ? ", " : "") + t.duplicates.hidden(hidden)}
    </li>
  );
}

/** How a value of a field of a table is written. */
function useText(table: StructureTable) {
  const { scope } = useObject();
  const country = useCountryName();
  const lists = useLists().data;
  return (name: string, value: JsonValue): string => {
    const key = name.replace(/^extended\./, "");
    if (key !== name) {
      const field = schemaOf(scope, table)?.fields.find((one) => one.key === key);
      return field ? valueText(field, value, scope.schemas) : String(value);
    }
    const text = String(value);
    const native = nativeFields(scope, table).find(({ field }) => field.key === key)?.field;
    if (native?.kind === "country") return country(text);
    if (native?.kind === "choice") {
      const statuses: Partial<Record<string, string>> = t.accounts.statuses;
      return statuses[text] ?? text;
    }
    const to = scope.links.find((one) => one.from === table.key && one.field === key)?.to;
    const list = lists?.find((one) => one.key === to);
    const found = list?.values.find((one) => one.key === text);
    return list && found ? pathName(list.values, found.id) : text;
  };
}

/** What is refused about the fields is told on the first one. */
function withFields(errors: Record<string, string>, error: unknown) {
  if (error instanceof ApiError && error.field === "fields") {
    return { ...errors, [`${LINE}0`]: messageOf(error) };
  }
  return errors;
}

const otherError = (error: unknown, properties: Property[]) =>
  error instanceof ApiError && error.field === "fields" ? null : (
    <OtherError error={error} properties={properties} />
  );

interface Props {
  table: StructureTable;
}

export function RuleGrid({ table, rule }: Props & { rule: DuplicateRule }) {
  const { data, error, refetch } = useForm(`duplicate_rules/${rule.id}`);
  if (!data) {
    return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
  }
  return <Known table={table} rule={rule} form={data} />;
}

function Known({ table, rule, form }: Props & { rule: DuplicateRule; form: DuplicateRuleForm }) {
  const { perform } = useTenant();
  const { scope, arrival } = useObject();
  const lock = useFieldLock();
  const locked = Boolean(lock);
  const [typed, setTyped] = useState<Draft | null>(null);
  const [done, setDone] = useState(arrival.notice ?? null);
  const [deleting, setDeleting] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(typed !== null, toSave);
  const goTo = useArrivals(leaving.leave);
  const { labels, fields, loose } = rule;
  const draft = typed ?? { labels, fields, loose };
  const url = `/schemas/duplicate_rules/${rule.id}`;
  const home: Place = { kind: "table", table: table.key };
  const save = useSchemaChange(
    (input: Draft) => perform(form.action, "PUT", url, { ...input, fields: sent(input.fields) }),
    () => {
      setTyped(null);
      setDone(t.objects.saved);
    },
  );
  const remove = useSchemaChange(async (action: Action<ModuleAction>) => {
    await perform(action, "DELETE", url);
    // Before the rules are read again: this one is not there any more.
    leaving.release();
    goTo(pathTo(scope.main.object, home), { notice: t.duplicates.deleted(named(labels)) });
  });
  const change = (next: Draft) => {
    setTyped(next);
    setDone(null);
  };
  const properties = propertiesOf(form, draft, table, locked, () =>
    change({ ...draft, fields: [...draft.fields, NO_FIELD] }),
  );
  return (
    <>
      <Grid
        form={toSave}
        subject={locked ? `${rule.id} locked` : rule.id}
        kind={t.duplicates.kind(ownName(table.one))}
        title={named(labels)}
        lock={lock}
        done={done}
        groups={groupsOf(properties)}
        properties={properties}
        values={{ ...valuesOf(draft), key: rule.key }}
        onChange={(key, value) => change(changed(draft, key, value))}
        errors={withFields(errorsOf(save.error, properties), save.error)}
        {...(!locked && { onSubmit: () => !save.isPending && save.mutate(draft) })}
        footer={
          <>
            {otherError(save.error, properties)}
            <SaveButton changed={typed !== null} busy={save.isPending} locked={locked} />
            {form.delete && (
              <Button danger locked={locked} onClick={() => setDeleting(true)}>
                {t.common.delete}
              </Button>
            )}
          </>
        }
      />
      {deleting && form.delete && (
        <Deletion
          name={named(labels)}
          what={t.duplicates.delete}
          error={remove.error}
          busy={remove.isPending}
          onConfirm={() => remove.mutate(form.delete!)}
          onClose={() => setDeleting(false)}
        >
          {t.duplicates.deleting}
        </Deletion>
      )}
      {leaving.dialog}
    </>
  );
}

export function NewRuleGrid({ table }: Props) {
  const form = useForm(`tables/${table.target}/duplicate_rules`);
  const rules = useDuplicateRules();
  const error = form.error ?? rules.error;
  if (form.data && rules.data) {
    const its = rules.data.filter(({ target }) => target === table.target);
    return <New table={table} form={form.data} taken={its.map(({ key }) => key)} />;
  }
  if (!error) return <Loading />;
  return (
    <LoadFailure
      error={error}
      retry={() => {
        void form.refetch();
        void rules.refetch();
      }}
    />
  );
}

function New({ table, form, taken }: Props & { form: DuplicateRuleForm; taken: string[] }) {
  const { tenant, perform } = useTenant();
  const { scope } = useObject();
  const lock = useFieldLock();
  const locked = Boolean(lock);
  const [draft, setDraft] = useState<Draft>({
    labels: {} as Labels,
    fields: [NO_FIELD],
    loose: true,
  });
  const [touched, setTouched] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(touched, toSave);
  const goTo = useArrivals(leaving.leave);
  const { object } = scope.main;
  const key = keyOf(draft.labels, taken, ruleKeyFor);
  const add = useSchemaChange(
    async ({ labels, fields, loose }: Draft) => {
      const input: DuplicateRuleInput = {
        key,
        labels: namesToSend(tenant, labels, LABELS),
        fields: sent(fields),
        loose,
      };
      const url = `/schemas/tables/${table.target}/duplicate_rules`;
      return perform<DuplicateRule>(form.action, "POST", url, input);
    },
    ({ id, labels }) => {
      leaving.release();
      const place: Place = { kind: "rule", table: table.key, rule: id };
      goTo(pathTo(object, place), { notice: t.duplicates.created(named(labels)) });
    },
  );
  const change = (next: Draft) => {
    setDraft(next);
    setTouched(true);
  };
  const properties = propertiesOf(form, draft, table, locked, () =>
    change({ ...draft, fields: [...draft.fields, NO_FIELD] }),
  );
  return (
    <>
      <Grid
        form={toSave}
        subject="new rule"
        making
        kind={t.duplicates.kind(ownName(table.one))}
        title={t.duplicates.add}
        lock={lock}
        groups={groupsOf(properties)}
        properties={properties}
        values={{ ...valuesOf(draft), key }}
        onChange={(property, value) => change(changed(draft, property, value))}
        errors={withFields(errorsOf(add.error, properties), add.error)}
        onSubmit={() => {
          if (!add.isPending && !locked) add.mutate(draft);
        }}
        footer={
          <>
            {otherError(add.error, properties)}
            <Button type="submit" primary locked={locked} busy={add.isPending}>
              {t.duplicates.create}
            </Button>
            <Button onClick={() => goTo(pathTo(object, { kind: "table", table: table.key }), {})}>
              {t.common.cancel}
            </Button>
          </>
        }
      />
      {leaving.dialog}
    </>
  );
}
