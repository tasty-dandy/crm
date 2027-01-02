import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useRef, useState } from "react";
import { ApiError } from "../../../api/error.ts";
import type { Action } from "../../../api/types/Action.ts";
import type { AlikeToday } from "../../../api/types/AlikeToday.ts";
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
import { MergeLink } from "../../records/merging/MergeLink.tsx";
import { useTyped } from "../../../ui/typing.ts";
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
import {
  type AlikeFields,
  linesOf,
  NO_FIELD,
  SAME,
  sent,
  sentAlike,
  withIgnored,
  withLevel,
  withLine,
} from "./ruleFields.ts";

/** What can be typed for a rule. A field not chosen yet is empty. */
type Draft = DuplicateRuleUpdate;

/** The table of the e-mails of the contacts. */
const EMAILS = "contacts.emails";

const LINE = "fields.";
/** How the field of a line is compared, and the words that it ignores. */
const LEVEL = "level.";
const IGNORED = "ignored.";

const isAlike = ({ fields, alike }: Draft) => fields.some((field) => alike[field]);

const valuesOf = ({ labels, fields, loose, alike }: Draft): Record<string, Value> => ({
  ...nameValues(labels),
  ...Object.fromEntries(fields.map((field, index) => [LINE + index, field || null])),
  ...Object.fromEntries(
    fields.flatMap((field, index) => [
      [LEVEL + index, alike[field]?.level ?? SAME],
      [IGNORED + index, alike[field]?.ignored ?? null],
    ]),
  ),
  loose,
  refused: fields.some((field) => alike[field])
    ? t.duplicates.alike.warned
    : t.duplicates.refused,
});

function changed(draft: Draft, key: string, value: Value): Draft {
  const labels = renamed(draft.labels, key, value);
  if (labels) return { ...draft, labels };
  if (key === "loose") return { ...draft, loose: value === true };
  const fieldOf = (start: string) => draft.fields[Number(key.slice(start.length))] ?? NO_FIELD;
  if (key.startsWith(LEVEL)) {
    return { ...draft, alike: withLevel(draft.alike, fieldOf(LEVEL), String(value ?? SAME)) };
  }
  if (key.startsWith(IGNORED)) {
    return { ...draft, alike: withIgnored(draft.alike, fieldOf(IGNORED), String(value ?? "")) };
  }
  if (!key.startsWith(LINE)) return draft;
  const line = Number(key.slice(LINE.length));
  return { ...draft, fields: withLine(draft.fields, line, String(value ?? "")) };
}

/** Without what is not chosen. */
const toSend = (draft: Draft): Draft => {
  const fields = sent(draft.fields);
  return { ...draft, fields, alike: sentAlike(draft.alike, fields) };
};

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
  { parameters, texts }: DuplicateRuleForm,
  draft: Draft,
  table: StructureTable,
  locked: boolean,
  /** Who changes these settings also sees what they find, even when nobody can change them now. */
  tells: boolean,
  add: () => void,
): Property[] {
  const { fields, loose, alike } = draft;
  const all = parameters.map((one) => propertyOf(one, locked));
  const compared = (key: string, start: string, index: number) =>
    all.filter((one) => one.key === key).map((one) => ({ ...one, key: start + index, group: "fields" }));
  const asked = all.find(({ key }) => key === "fields");
  const choices = asked?.type === "choice" ? asked.choices : [];
  const lines = linesOf(choices, fields, t.duplicates.removeField).flatMap(
    (choices, index): Property[] => [{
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
    },
    // Only texts can be alike.
    ...(texts.includes(fields[index] ?? NO_FIELD) ? compared("level", LEVEL, index) : []),
    ...(alike[fields[index] ?? NO_FIELD] ? compared("ignored", IGNORED, index) : []),
    ],
  );
  return [
    ...all.flatMap((one) => {
      if (one.key === "fields") return lines;
      if (one.key === "level" || one.key === "ignored") return [];
      if (one.key !== "loose") return [one];
      // What is alike never minds them.
      const isAsked = fields.some((field) => !alike[field]);
      return isAsked ? [{ ...one, group: "comparison" }] : [];
    }),
    {
      ...READ_ONLY,
      key: "refused",
      label: t.duplicates.ifDuplicate,
      group: "comparison",
      ...(isAlike(draft)
        ? { help: t.duplicates.alike.warnedHelp }
        : // What two people share, like the e-mail of a company, cannot be there twice.
          table.kind !== "object" && {
            help: table.target === EMAILS ? t.duplicates.sharedEmail : t.duplicates.shared,
          }),
    },
    ...(!tells
      ? []
      : [
          {
            key: "today",
            label: isAlike(draft) ? t.duplicates.alike.found : t.duplicates.found,
            group: "today",
            type: "custom",
            render: ({ id }) => (
              <output id={id}>
                <Today table={table} fields={sent(fields)} loose={loose} alike={toSend(draft).alike} />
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
  alike,
}: {
  table: StructureTable;
  fields: string[];
  loose: boolean;
  alike: AlikeFields;
}) {
  const { tenant, api } = useTenant();
  const query = new URLSearchParams({
    fields: fields.join(","),
    loose: String(loose),
    alike: JSON.stringify(alike),
  });
  const { data, error } = useQuery({
    queryKey: [tenant.id, "schemas", "duplicates", table.target, fields, loose, alike],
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
  if (data.alike) return <LooksLike found={data.alike} records={records} />;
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

/** The records that look like each other, the nearest first. */
function LooksLike({ found, records }: { found: AlikeToday; records: number }) {
  const texts = t.duplicates.alike;
  const { count, more, among, pairs } = found;
  const looked = among ?? records;
  return (
    <>
      <span className="pg-status">
        {count > 0 ? texts.some(count, more, looked) : texts.none(looked)}
      </span>
      {pairs.length > 0 && (
        <table aria-label={texts.found}>
          <thead>
            <tr>
              <th scope="col">{texts.record}</th>
              <th scope="col">{texts.looksLike}</th>
            </tr>
          </thead>
          <tbody>
            {pairs.map(({ one, other }) => (
              <tr key={one.id + other.id}>
                <td data-label={texts.record}>
                  <ToRecord target={one.target} id={one.id}>
                    {one.name}
                  </ToRecord>
                </td>
                <td data-label={texts.looksLike}>
                  <ToRecord target={other.target} id={other.id}>
                    {other.name}
                  </ToRecord>{" "}
                  <MergeLink records={[one, other]} />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {pairs.length < count && <span className="pg-help">{t.duplicates.more}</span>}
      {among !== null && <span className="pg-help">{texts.among(among)}</span>}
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
      {hidden > 0 && (records.length > 0 ? ", " : "") + t.duplicates.hidden(hidden)}{" "}
      <MergeLink records={records} />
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
  const { perform, can } = useTenant();
  const { scope, arrival } = useObject();
  const lock = useFieldLock();
  const locked = Boolean(lock);
  const [done, setDone] = useState(arrival.notice ?? null);
  const [deleting, setDeleting] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const { labels, fields, loose, alike } = rule;
  const { typed, draft, setTyped, sends, keeps } = useTyped<Draft>({ labels, fields, loose, alike });
  const leaving = useUnsavedChanges(typed !== null, toSave);
  const goTo = useArrivals(leaving.leave);
  const url = `/schemas/duplicate_rules/${rule.id}`;
  const home: Place = { kind: "table", table: table.key };
  const save = useSchemaChange(
    (input: Draft) => {
      sends(input);
      return perform(form.action, "PUT", url, toSend(input));
    },
    () => {
      setDone(keeps() ? t.objects.saved : null);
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
  const properties = propertiesOf(form, draft, table, locked, can("schemas.write"), () =>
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
  const { tenant, perform, can } = useTenant();
  const { scope } = useObject();
  const lock = useFieldLock();
  const locked = Boolean(lock);
  const [draft, setDraft] = useState<Draft>({
    labels: {} as Labels,
    fields: [NO_FIELD],
    loose: true,
    alike: {},
  });
  const [touched, setTouched] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(touched, toSave);
  const goTo = useArrivals(leaving.leave);
  const { object } = scope.main;
  const key = keyOf(draft.labels, taken, ruleKeyFor);
  const add = useSchemaChange(
    async (draft: Draft) => {
      const { labels, ...compared } = toSend(draft);
      const input: DuplicateRuleInput = {
        key,
        labels: namesToSend(tenant, labels, LABELS),
        ...compared,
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
  const properties = propertiesOf(form, draft, table, locked, can("schemas.write"), () =>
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
