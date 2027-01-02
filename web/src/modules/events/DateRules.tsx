/** What sends an event: people, and the dates of the records. */
import { useQuery } from "@tanstack/react-query";
import { useContext, useEffect, useRef, useState } from "react";
import { Link, Navigate, useLocation, useParams, useSearchParams } from "react-router";
import type { Action } from "../../api/types/Action.ts";
import type { BusinessEvent } from "../../api/types/BusinessEvent.ts";
import type { DateDeed } from "../../api/types/DateDeed.ts";
import type { DateObject } from "../../api/types/DateObject.ts";
import type { DateRule } from "../../api/types/DateRule.ts";
import type { DateRuleInput } from "../../api/types/DateRuleInput.ts";
import type { DateRuleUpdate } from "../../api/types/DateRuleUpdate.ts";
import type { GuardDetail } from "../../api/types/GuardDetail.ts";
import type { PresetFill } from "../../api/types/PresetFill.ts";
import type { Usage } from "../../api/types/Usage.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import { Modules } from "../../core/module.ts";
import { addressWith, forget, keep, kept, RESUMED } from "../../core/stash.ts";
import { useTenant } from "../../core/tenant.ts";
import { UnknownPage } from "../../core/TenantShell.tsx";
import { t } from "../../i18n/index.ts";
import { named, ownName } from "../../i18n/names.ts";
import { capital } from "../../i18n/words.ts";
import type { Control, Property, Value } from "../../property-grid/index.ts";
import {
  Button,
  LinkButton,
  LoadFailure,
  Loading,
  SaveButton,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { useTyped } from "../../ui/typing.ts";
import { guardProperty } from "../guards/guardProperty.tsx";
import type { Returned } from "../guards/roundTrip.ts";
import { Deletion, errorsOf, Grid, OtherError } from "../schemas/objects/Grid.tsx";
import { useModuleLock } from "../schemas/objects/ModuleGrid.tsx";
import type { Arrival } from "../schemas/objects/scope.ts";
import { readNumber, typedNumber } from "../schemas/numbers.ts";
import { useSchemaChange } from "../schemas/queries.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { activeOnly } from "../schemas/values.ts";
import { keyOptions } from "../schemas/valueTree.ts";
import { eventPath, NEW_DATE, rulePath } from "./address.ts";
import {
  byName,
  fillChoices,
  fillFrom,
  fillKey,
  inputOf,
  movedTo,
  newRule,
  placeChoices,
  placeFrom,
  placeKey,
  ruleText,
  withCurrent,
} from "./dateRules.ts";
import { useApplicationEvents } from "./queries.ts";
import "./dates.css";

type EventField = ExtendedSchema["fields"][number];

/** Read again with the schemas, whose changes can change them. */
export function useDateRules() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "schemas", "dates"],
    queryFn: () => api<DateRule[]>("GET", "/agenda/rules"),
    refetchOnMount: "always",
  });
}

function useDateObjects(event: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "schemas", "dates", "objects", event],
    queryFn: () => api<DateObject[]>("GET", `/agenda/events/${event}/objects`),
  });
}

/** From anywhere that tells what uses something: it is set in the page of its event. */
export function OneDateRule() {
  const { id = "" } = useParams();
  const { path } = useTenant();
  const rules = useDateRules();
  const events = useApplicationEvents();
  if (!rules.data || !events.data) {
    const failed = [rules, events].find(({ error }) => error);
    return failed ? (
      <LoadFailure error={failed.error} retry={() => void failed.refetch()} />
    ) : (
      <Loading />
    );
  }
  const rule = rules.data.find((one) => one.id === id);
  const event = events.data.own.find(({ key }) => key === rule?.event);
  return event ? <Navigate to={path(rulePath(event.id, id))} replace /> : <UnknownPage />;
}

const deed = (actions: Action<DateDeed>[], key: DateDeed) =>
  actions.find((one) => one.key === key)!;

/** Where people are asked to send it. The rest does it on its own. */
const BY_PEOPLE = new Set(["widget", "form", "page"]);

/** « Ce qui le déclenche », then « Ce qui l'écoute ». */
export function Around({
  event,
  rules,
  open,
  actions,
}: {
  event: BusinessEvent;
  rules: DateRule[];
  /** Id of the one that is open, if one is. */
  open: string | null;
  actions: Action<DateDeed>[];
}) {
  const { path } = useTenant();
  const adding = deed(actions, "add");
  const lock = useModuleLock();
  const senders = event.sent_by.filter(({ object }) => object !== "date_rule");
  const texts = t.dates;
  return (
    <>
      <section className="card stack" aria-label={texts.sentBy}>
        <h2>{texts.sentBy}</h2>
        {senders.length + rules.length === 0 && <p className="muted">{t.events.unused}</p>}
        <ul className="stack tight">
          <Those
            uses={senders}
            kind={({ object }) => (BY_PEOPLE.has(object) ? texts.person : t.events.automatic)}
          />
          {rules.map((rule) => (
            <li key={rule.id} className="date-line">
              <Link
                className="link"
                to={path(rulePath(event.id, rule.id))}
                aria-current={rule.id === open ? "true" : undefined}
              >
                {ruleText(rule)}
              </Link>
              <span className="muted">{texts.date}</span>
            </li>
          ))}
        </ul>
        {!lock && (
          <div className="row">
            <LinkButton to={path(rulePath(event.id, NEW_DATE))}>＋ {ownName(adding.names)}</LinkButton>
          </div>
        )}
      </section>
      <section className="card stack" aria-label={texts.heardBy}>
        <h2>{texts.heardBy}</h2>
        {event.heard_by.length === 0 && <p className="muted">{t.events.nobody}</p>}
        <ul className="stack tight">
          <Those uses={event.heard_by} kind={() => t.events.automatic} />
        </ul>
      </section>
    </>
  );
}

/** Each leads to its own page, and says what it is. */
function Those({ uses, kind }: { uses: Usage[]; kind: (use: Usage) => string }) {
  const { path } = useTenant();
  const modules = useContext(Modules);
  return uses.map((use) => {
    const look = modules.map(({ objects }) => objects?.[use.object]).find(Boolean);
    const to = look?.path?.(use.id);
    return (
      <li key={use.object + use.id} className="date-line">
        {to ? (
          <Link className="link" to={path(to)}>
            {named(use.labels)}
          </Link>
        ) : (
          <span>{named(use.labels)}</span>
        )}
        <span className="muted">{kind(use)}</span>
      </li>
    );
  });
}

interface PanelProps {
  event: BusinessEvent;
  /** `null` for a new one. */
  rule: DateRule | null;
  schema: ExtendedSchema;
  guards: GuardDetail[];
  actions: Action<DateDeed>[];
}

export function DatePanel(props: PanelProps) {
  const objects = useDateObjects(props.event.key);
  if (!objects.data) {
    return objects.error ? (
      <LoadFailure error={objects.error} retry={() => void objects.refetch()} />
    ) : (
      <Loading />
    );
  }
  if (!props.rule && !objects.data.some(({ dates }) => dates.length > 0)) {
    return (
      <Grid
        subject={NEW_DATE}
        kind={t.dates.date}
        title={t.dates.create}
        warning={t.dates.noDate}
        groups={[]}
        properties={[]}
        values={{}}
      />
    );
  }
  return <Panel {...props} objects={objects.data} />;
}

/** What is kept while someone makes a guard. */
interface Kept {
  draft: DateRuleInput;
  version: number;
}

function Panel({
  event,
  rule,
  schema,
  guards,
  actions,
  objects,
}: PanelProps & { objects: DateObject[] }) {
  const { tenant, perform, path } = useTenant();
  const of = (key: DateDeed) => deed(actions, key);
  const [adding, changing, deletion] = [of("add"), of("change"), of("delete")];
  const location = useLocation();
  const [params] = useSearchParams();
  const lock = useModuleLock();
  const readOnly = lock !== null;
  const texts = t.dates;
  const stash = `date.${event.id}.${rule?.id ?? NEW_DATE}`;
  const [resumed] = useState(() =>
    params.has(RESUMED) ? kept<Kept>(tenant.id, stash) : null,
  );
  const start = rule ? inputOf(rule) : newRule(objects);
  const { typed, draft, setTyped, sends, keeps } = useTyped<DateRuleInput>(start, () => {
    if (!resumed) return null;
    const guard = (location.state as Returned | null)?.guard;
    return guard ? { ...resumed.draft, guard } : resumed.draft;
  });
  // That of what is being changed: someone else may have saved since.
  const [version, setVersion] = useState(resumed?.version ?? rule?.version ?? 0);
  const [done, setDone] = useState((location.state as Arrival | null)?.notice ?? null);
  const [deleting, setDeleting] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(typed !== null, toSave);
  const here = eventPath(event.id);

  // This one is only taken back once.
  useEffect(() => {
    if (!resumed) return;
    const query = new URLSearchParams(window.location.search);
    query.delete(RESUMED);
    history.replaceState(
      { ...history.state, usr: null },
      "",
      addressWith(window.location.pathname, query),
    );
    forget(tenant.id, stash);
  }, [resumed, tenant.id, stash]);

  const save = useSchemaChange(
    (entered: DateRuleInput) => {
      sends(entered);
      const { amount, ...rest } = entered;
      // Without any, the server says what it can be.
      const input = { ...rest, amount: Number.isNaN(amount) ? -1 : amount };
      if (!rule) {
        return perform<DateRule>(adding, "POST", `/agenda/events/${event.key}/rules`, input);
      }
      const body: DateRuleUpdate = { version, rule: input };
      return perform<DateRule>(changing, "PUT", `/agenda/rules/${rule.id}`, body);
    },
    (saved) => {
      if (rule) {
        setVersion(saved.version);
        setDone(keeps() ? texts.saved : null);
        return;
      }
      leaving.release();
      const state: Arrival = { notice: texts.created };
      leaving.leave(path(rulePath(event.id, saved.id)), { replace: true, state });
    },
  );
  const remove = useSchemaChange(async () => {
    if (rule) await perform(deletion, "DELETE", `/agenda/rules/${rule.id}`);
    // Before the rules are read again: this one is not there any more.
    leaving.release();
    leaving.leave(path(here), { replace: true });
  });
  const change = (part: Partial<DateRuleInput>) => {
    if (typed === null) setVersion(rule?.version ?? 0);
    setTyped({ ...draft, ...part });
    setDone(null);
    if (save.error) save.reset();
  };
  const object = objects.find((one) => one.object === draft.object);
  const fields = activeOnly(schema.fields);
  const fill = (key: string, value: PresetFill | null) => {
    const { [key]: _, ...others } = draft.values;
    change({ values: value ? { ...others, [key]: value } : others });
  };
  const query = new URLSearchParams({ [RESUMED]: "1" });

  const properties: Property[] = [
    {
      key: "object",
      label: texts.object,
      group: "general",
      type: "choice",
      required: true,
      readOnly,
      choices: withCurrent(
        objects
          .filter(({ dates }) => dates.length > 0)
          .map(({ object, one }) => ({ value: object, label: capital(named(one)) }))
          .toSorted(byName),
        draft.object,
      ),
    },
    {
      key: "field",
      label: texts.field,
      group: "general",
      type: "choice",
      required: true,
      readOnly,
      choices: withCurrent(
        (object?.dates ?? []).map(({ key, labels }) => ({ value: key, label: named(labels) })),
        draft.field,
      ),
    },
    readOnly
      ? { key: "amount", label: texts.when, group: "general", type: "text", readOnly }
      : {
          key: "amount",
          label: texts.when,
          group: "general",
          type: "custom",
          needs: { filled: !Number.isNaN(draft.amount) },
          render: (control) => <When control={control} draft={draft} onChange={change} />,
        },
    readOnly
      ? { key: "at", label: texts.at, group: "general", type: "text", readOnly }
      : {
          key: "at",
          label: texts.at,
          group: "general",
          type: "custom",
          needs: { filled: draft.at !== "" },
          render: (control) => (
            <input
              id={control.id}
              aria-describedby={control["aria-describedby"]}
              aria-invalid={control["aria-invalid"]}
              type="time"
              className="pg-input date-time"
              required
              value={draft.at}
              onChange={({ target }) => change({ at: target.value })}
            />
          ),
        },
    {
      key: "timezone",
      label: texts.timezone,
      group: "general",
      type: "choice",
      required: true,
      readOnly,
      choices: withCurrent(placeChoices(object, tenant.timezone), placeKey(draft.timezone)),
      ...(draft.timezone && { help: texts.ofAddress }),
    },
    readOnly
      ? {
          key: "guard",
          label: texts.guard,
          group: "general",
          type: "text",
          readOnly,
        }
      : guardProperty(
          {
            guards,
            back: addressWith(rulePath(event.id, rule?.id ?? NEW_DATE), query),
            from: named(event.labels),
            onChange: (guard) => change({ guard }),
            onLeave: (to) => {
              const stashed: Kept = { draft, version };
              keep(tenant.id, stash, stashed);
              // For whoever comes back with the button of the browser.
              history.replaceState(
                history.state,
                "",
                addressWith(window.location.pathname, query),
              );
              leaving.release();
              leaving.leave(path(to));
            },
          },
          {
            property: "guard",
            group: "general",
            label: texts.guard,
            object: draft.object,
            value: draft.guard ?? undefined,
            none: texts.noGuard,
            help: texts.guardHelp,
          },
        ),
    {
      key: "when_past",
      label: texts.whenPast,
      group: "general",
      type: "choice",
      required: true,
      readOnly,
      choices: (["nothing", "send"] as const).map((value) => ({
        value,
        label: texts.past[value],
      })),
      help: texts.pastHelp[draft.when_past],
    },
    ...fields.flatMap((field) =>
      fillProperties(field, schema, draft.values[field.key], object, readOnly, (value) =>
        fill(field.key, value),
      ),
    ),
  ];
  const guard = guards.find(({ key }) => key === draft.guard);
  const values: Record<string, Value> = {
    object: draft.object || null,
    field: draft.field || null,
    amount: texts.delay(draft.amount, draft.unit, draft.side),
    at: draft.at,
    // The empty one is a choice like the others.
    timezone: placeKey(draft.timezone),
    guard: draft.guard ? (guard ? named(guard.labels) : draft.guard) : texts.noGuard,
    when_past: draft.when_past,
    ...Object.fromEntries(
      fields.map(({ key }) => [`values.${key}`, fillKey(draft.values[key])]),
    ),
  };
  const onChange = (key: string, value: Value) => {
    const text = String(value ?? "");
    if (key === "object") {
      const chosen = objects.find((one) => one.object === text);
      if (chosen) change(movedTo(draft, chosen));
    } else if (key === "field") change({ field: text });
    else if (key === "timezone") change({ timezone: placeFrom(object, text) });
    else if (key === "when_past") change({ when_past: text === "send" ? "send" : "nothing" });
    else if (key.startsWith("values.")) fill(key.slice("values.".length), fillFrom(text));
  };
  return (
    <>
      <Grid
        form={toSave}
        subject={rule?.id ?? NEW_DATE}
        kind={texts.date}
        title={rule ? ruleText(rule) : texts.create}
        lock={lock?.why}
        done={readOnly ? null : done}
        groups={[
          { key: "general", label: texts.moment },
          ...(fields.length > 0
            ? [{ key: "values", label: texts.values, help: texts.valuesHelp }]
            : []),
        ]}
        properties={properties}
        values={values}
        errors={errorsOf(save.error, properties)}
        onChange={onChange}
        {...(!readOnly && { onSubmit: () => !save.isPending && save.mutate(draft) })}
        footer={
          lock ? (
            lock.action
          ) : (
            <>
              <OtherError error={save.error} properties={properties} />
              {rule ? (
                <>
                  <SaveButton changed={typed !== null} busy={save.isPending} />
                  <Button danger onClick={() => setDeleting(true)}>{t.common.delete}</Button>
                </>
              ) : (
                <>
                  <Button type="submit" primary busy={save.isPending}>
                    {ownName(adding.names)}
                  </Button>
                  <LinkButton to={path(here)}>{t.common.cancel}</LinkButton>
                </>
              )}
            </>
          )
        }
      />
      {deleting && rule && (
        <Deletion
          name={ruleText(rule)}
          what={ownName(deletion.names)}
          error={remove.error}
          busy={remove.isPending}
          onConfirm={() => remove.mutate(undefined)}
          onClose={() => {
            setDeleting(false);
            remove.reset();
          }}
        >
          {texts.deleteHelp}
        </Deletion>
      )}
      {leaving.dialog}
    </>
  );
}

/** « 30 | jours | avant », on one line. */
function When({
  control,
  draft,
  onChange,
}: {
  control: Control;
  draft: DateRuleInput;
  onChange: (part: Partial<DateRuleInput>) => void;
}) {
  const { "aria-labelledby": label, ...tied } = control;
  const texts = t.dates;
  return (
    <fieldset className="date-when" aria-labelledby={label}>
      <input
        {...tied}
        type="number"
        className="pg-input"
        min={0}
        max={3650}
        required
        aria-label={texts.amount}
        value={Number.isNaN(draft.amount) ? "" : draft.amount}
        onChange={({ target }) => onChange({ amount: Math.trunc(target.valueAsNumber) })}
      />
      <select
        className="pg-input"
        aria-label={texts.unit}
        value={draft.unit}
        onChange={({ target }) => onChange({ unit: target.value as DateRuleInput["unit"] })}
      >
        {(["day", "week", "month"] as const).map((unit) => (
          <option key={unit} value={unit}>
            {texts.units[unit]}
          </option>
        ))}
      </select>
      <select
        className="pg-input"
        aria-label={texts.side}
        value={draft.side}
        onChange={({ target }) => onChange({ side: target.value as DateRuleInput["side"] })}
      >
        {(["before", "after"] as const).map((side) => (
          <option key={side} value={side}>
            {texts.sides[side]}
          </option>
        ))}
      </select>
    </fieldset>
  );
}

/** Where the field of an event takes its value, then this value if it is always the same. */
function fillProperties(
  field: EventField,
  schema: ExtendedSchema,
  fill: PresetFill | undefined,
  object: DateObject | undefined,
  readOnly: boolean,
  onChange: (fill: PresetFill | null) => void,
): Property[] {
  const key = `values.${field.key}`;
  const name = named(field.labels);
  const from: Property = {
    key,
    label: name,
    group: "values",
    type: "choice",
    // The empty one is a choice like the others: the server refuses it for a required field.
    required: true,
    readOnly,
    choices: withCurrent(fillChoices(object, field.key), fillKey(fill)),
  };
  if (fill?.mode !== "constant") return [from];
  // Several values that are always the same: one is enough.
  const value = field.multiple && Array.isArray(fill.value) ? (fill.value[0] ?? null) : fill.value;
  const set = (value: JsonValue) =>
    onChange({ mode: "constant", value: field.multiple && value !== null ? [value] : value });
  return [
    from,
    {
      key: `constant.${field.key}`,
      label: t.dates.valueOf(name),
      group: "values",
      type: "custom",
      render: (control) => (
        <Constant
          control={control}
          field={field}
          schema={schema}
          value={value}
          readOnly={readOnly}
          onChange={set}
        />
      ),
    },
  ];
}

function Constant({
  control,
  field,
  schema,
  value,
  readOnly,
  onChange,
}: {
  control: Control;
  field: EventField;
  schema: ExtendedSchema;
  value: JsonValue;
  readOnly: boolean;
  onChange: (value: JsonValue) => void;
}) {
  const { "aria-labelledby": _, ...tied } = control;
  const text = value === null ? "" : String(value);
  // Keeps what is typed: « 1, » is on its way to be a number.
  const [number, setNumber] = useState(() =>
    typeof value === "number" ? typedNumber(value) : text,
  );
  const common = { ...tied, className: "pg-input", disabled: readOnly };
  if (field.type === "boolean" || field.type === "list") {
    const values = schema.lists.find(({ key }) => key === field.list)?.values ?? [];
    const options =
      field.type === "list"
        ? keyOptions(values, text)
        : [
            { value: "true", label: t.common.yes },
            { value: "false", label: t.common.no },
          ];
    const read = (chosen: string) => (field.type === "boolean" ? chosen === "true" : chosen);
    return (
      <select
        {...common}
        value={text}
        onChange={({ target }) => onChange(target.value ? read(target.value) : null)}
      >
        <option value="">{t.objects.choose}</option>
        {options.map(({ value, label }) => (
          <option key={value} value={value}>
            {label}
          </option>
        ))}
      </select>
    );
  }
  if (field.type === "number") {
    return (
      <input
        {...common}
        inputMode="decimal"
        autoComplete="off"
        value={number}
        onChange={({ target }) => {
          setNumber(target.value);
          const typed = target.value.trim();
          onChange(typed ? (readNumber(typed) ?? typed) : null);
        }}
      />
    );
  }
  return (
    <input
      {...common}
      autoComplete="off"
      {...(field.type === "date" && { type: "date", max: "9999-12-31" })}
      value={text}
      onChange={({ target }) => onChange(target.value || null)}
    />
  );
}
