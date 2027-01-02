/** A rule that refuses an action on the records that meet a guard, in the grid of « Modules ». */
import { type ReactNode, useRef, useState } from "react";
import { useNavigate } from "react-router";
import type { Parameter } from "../../api/types/Parameter.ts";
import type { RefusalRule } from "../../api/types/RefusalRule.ts";
import type { RefusalRuleDetail } from "../../api/types/RefusalRuleDetail.ts";
import type { RefusalRuleForm } from "../../api/types/RefusalRuleForm.ts";
import { keep, RESUMED } from "../../core/stash.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import type { Control, Property } from "../../property-grid/index.ts";
import {
  Button,
  Checkbox,
  LoadFailure,
  Loading,
  SaveButton,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { useTyped } from "../../ui/typing.ts";
import { guardProperty } from "../guards/guardProperty.tsx";
import { useGuards } from "../guards/queries.ts";
import { useArrivals } from "../schemas/objects/FieldGrid.tsx";
import {
  Deletion,
  errorsOf,
  Grid,
  LABELS,
  OtherError,
  useFieldLock,
} from "../schemas/objects/Grid.tsx";
import { useResumed } from "../schemas/objects/linkGuards.ts";
import { namesToSend } from "../schemas/objects/naming.ts";
import { groupOf, propertyOf } from "../schemas/objects/parameters.ts";
import { pathTo, type Place } from "../schemas/objects/place.ts";
import { useObject } from "../schemas/objects/scope.ts";
import { useSchemaChange } from "../schemas/queries.ts";
import { changed, type Draft, NEW, valuesOf, withOne } from "./draft.ts";
import { RULES, useRefusalForm } from "./queries.ts";
import "./refusals.css";

/** Several of the choices that the server offers, or none. */
function Several({
  control,
  offered,
  chosen,
  locked,
  onChange,
}: {
  control: Control;
  offered: Parameter;
  chosen: string[];
  locked: boolean;
  onChange: (chosen: string[]) => void;
}) {
  const { id, ...tied } = control;
  const known = offered.choices.map(({ value, names }) => ({ value, label: named(names) }));
  // Deleted since: it can still be taken away.
  const gone = chosen.filter((one) => known.every(({ value }) => value !== one));
  return (
    <fieldset id={id} {...tied} className="refusal-choices">
      {[...known, ...gone.map((value) => ({ value, label: t.refusals.gone }))].map(
        ({ value, label }) => (
          <Checkbox
            key={value}
            label={label}
            checked={chosen.includes(value)}
            disabled={locked}
            onChange={(is) => onChange(withOne(chosen, value, is))}
          />
        ),
      )}
    </fieldset>
  );
}

interface Options {
  form: RefusalRuleForm;
  place: Place;
  from: string;
  draft: Draft;
  /** Whether something would be lost without it. */
  typed: boolean;
  locked: boolean;
  change: (draft: Draft) => void;
  leaving: ReturnType<typeof useUnsavedChanges>;
}

/** The lines of the grid: those that the server asks for, with how each is chosen. */
function useProperties({ form, place, from, draft, typed, locked, change, leaving }: Options) {
  const { tenant, path } = useTenant();
  const { object } = useObject().scope.main;
  const navigate = useNavigate();
  const guards = useGuards().data ?? [];
  const here = pathTo(object, place);
  return form.parameters.map((one): Property => {
    const { key, group } = one;
    const shown = propertyOf(one, locked);
    if (key === "fields" || key === "roles") {
      const help = "help" in shown ? shown.help : undefined;
      return {
        key,
        group,
        label: shown.label,
        ...(help && { help }),
        type: "custom",
        render: (control) => (
          <Several
            control={control}
            offered={one}
            chosen={draft[key]}
            locked={locked}
            onChange={(chosen) => change({ ...draft, [key]: chosen })}
          />
        ),
      };
    }
    if (key !== "guard") return shown;
    if (locked) {
      const guard = guards.find((one) => one.key === draft.guard);
      const onOpen = guard && (() => void navigate(path(`objets/guards/${guard.id}`)));
      return { ...shown, ...(onOpen && { onOpen }) } as Property;
    }
    return guardProperty(
      {
        guards,
        back: `${here}?${RESUMED}=1`,
        from,
        onChange: (guard) => change({ ...draft, guard: guard ?? "" }),
        onLeave(to) {
          keep(tenant.id, here, { draft, changed: typed, property: "guard" });
          leaving.release();
          leaving.leave(path(to));
        },
      },
      {
        property: key,
        group,
        label: shown.label,
        object,
        value: draft.guard || undefined,
        none: t.objects.choose,
        ...(shown.help && { help: shown.help }),
      },
    );
  });
}

/** Nobody could correct what makes the rule refuse: it is told before it is saved. */
const stuckIn = ({ stuck }: RefusalRuleForm): ReactNode =>
  stuck.length > 0 && t.refusals.stuck(stuck.map(named));

const homeOf = (table: string): Place => ({ kind: "table", table });

export function RefusalGrid({ rule }: { rule: RefusalRuleDetail }) {
  const place: Place = { kind: "refusal", refusal: rule.id };
  const resumed = useResumed<Draft>(place);
  const { labels, action, fields, guard, message, roles } = rule;
  const typing = useTyped<Draft>({ labels, action, fields, guard, message, roles }, resumed);
  const { draft } = typing;
  const { data, error, refetch } = useRefusalForm(rule.id, rule.object, draft);
  if (!data) {
    return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
  }
  return <Known {...{ rule, place, typing }} form={data} />;
}

function Known({
  rule,
  place,
  typing: { typed, setTyped, draft, sends, keeps },
  form,
}: {
  rule: RefusalRuleDetail;
  place: Place;
  typing: ReturnType<typeof useTyped<Draft>>;
  form: RefusalRuleForm;
}) {
  const { perform } = useTenant();
  const { scope, arrival } = useObject();
  const lock = useFieldLock();
  const locked = Boolean(lock);
  const [done, setDone] = useState(arrival.notice ?? null);
  const [deleting, setDeleting] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(typed !== null, toSave);
  const goTo = useArrivals(leaving.leave);
  const name = named(rule.labels);
  const url = `${RULES}/${rule.id}`;
  const change = (next: Draft) => {
    setTyped(next);
    setDone(null);
  };
  const save = useSchemaChange(
    (input: Draft) => {
      sends(input);
      return perform(form.action, "PUT", url, input);
    },
    () => {
      setDone(keeps() ? t.objects.saved : null);
    },
  );
  const remove = useSchemaChange(async (action: NonNullable<RefusalRuleForm["delete"]>) => {
    await perform(action, "DELETE", url);
    // Before the rules are read again: this one is not there any more.
    leaving.release();
    goTo(pathTo(scope.main.object, homeOf(scope.main.key)), { notice: t.refusals.deleted(name) });
  });
  const typing = { form, place, from: name, draft, typed: typed !== null, locked, change, leaving };
  const properties = useProperties(typing);
  const warning = rule.broken ? t.refusals.broken(name) : stuckIn(form);
  return (
    <>
      <Grid
        form={toSave}
        subject={locked ? `${rule.id} locked` : rule.id}
        kind={t.refusals.kind}
        title={name}
        lock={lock}
        warning={warning}
        done={done}
        groups={form.groups.map(groupOf)}
        properties={properties}
        values={{ ...valuesOf(draft), key: rule.key }}
        onChange={(key, value) => change(changed(draft, key, value))}
        errors={errorsOf(save.error, properties)}
        {...(!locked && { onSubmit: () => !save.isPending && save.mutate(draft) })}
        footer={
          <>
            <OtherError error={save.error} properties={properties} />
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
          name={name}
          what={t.refusals.delete}
          error={remove.error}
          busy={remove.isPending}
          onConfirm={() => remove.mutate(form.delete!)}
          onClose={() => setDeleting(false)}
        >
          {t.refusals.deleting}
        </Deletion>
      )}
      {leaving.dialog}
    </>
  );
}

const PLACE: Place = { kind: "newRefusal" };

export function NewRefusalGrid() {
  const { object } = useObject().scope.main;
  const resumed = useResumed<Draft>(PLACE);
  const [typed, setTyped] = useState(resumed);
  const draft = typed ?? NEW;
  const { data, error, refetch } = useRefusalForm(null, object, draft);
  if (!data) {
    return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
  }
  return <New {...{ typed, setTyped, draft }} form={data} />;
}

function New({
  typed,
  setTyped,
  draft,
  form,
}: {
  typed: Draft | null;
  setTyped: (draft: Draft) => void;
  draft: Draft;
  form: RefusalRuleForm;
}) {
  const { tenant, perform } = useTenant();
  const { main } = useObject().scope;
  const lock = useFieldLock();
  const locked = Boolean(lock);
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(typed !== null, toSave);
  const goTo = useArrivals(leaving.leave);
  const add = useSchemaChange(
    async (input: Draft) =>
      perform<RefusalRule>(form.action, "POST", RULES, {
        ...input,
        object: main.object,
        // The one in English makes its key, and the company may not use this language.
        labels: namesToSend(tenant, input.labels, LABELS),
      }),
    ({ id, labels }) => {
      leaving.release();
      const place: Place = { kind: "refusal", refusal: id };
      goTo(pathTo(main.object, place), { notice: t.refusals.created(named(labels)) });
    },
  );
  const from = named(draft.labels) || t.refusals.kind;
  const typing = { form, place: PLACE, from, draft, typed: typed !== null, locked, change: setTyped, leaving };
  const properties = useProperties(typing);
  return (
    <>
      <Grid
        form={toSave}
        subject="new refusal rule"
        making
        kind={t.refusals.kind}
        title={t.refusals.add}
        lock={lock}
        warning={stuckIn(form)}
        groups={form.groups.map(groupOf)}
        properties={properties}
        values={valuesOf(draft)}
        onChange={(key, value) => setTyped(changed(draft, key, value))}
        errors={errorsOf(add.error, properties)}
        onSubmit={() => {
          if (!add.isPending && !locked) add.mutate(draft);
        }}
        footer={
          <>
            <OtherError error={add.error} properties={properties} />
            <Button type="submit" primary locked={locked} busy={add.isPending}>
              {t.refusals.create}
            </Button>
            <Button onClick={() => goTo(pathTo(main.object, homeOf(main.key)), {})}>
              {t.common.cancel}
            </Button>
          </>
        }
      />
      {leaving.dialog}
    </>
  );
}
