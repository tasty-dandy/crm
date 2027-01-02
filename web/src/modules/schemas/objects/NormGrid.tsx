import { useRef, useState } from "react";
import { useNavigate } from "react-router";
import { ApiError } from "../../../api/error.ts";
import type { Action } from "../../../api/types/Action.ts";
import type { Labels } from "../../../api/types/Labels.ts";
import type { Language } from "../../../api/types/Language.ts";
import type { Norm } from "../../../api/types/Norm.ts";
import type { NormDeed } from "../../../api/types/NormDeed.ts";
import type { NormInput } from "../../../api/types/NormInput.ts";
import type { NormUpdate } from "../../../api/types/NormUpdate.ts";
import type { TenantAccess } from "../../../api/types/TenantAccess.ts";
import { languagesOf } from "../../../core/languages.ts";
import { useOrigin } from "../../../core/origin.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import { languageName } from "../../../i18n/words.ts";
import type { Group, Property, Value } from "../../../property-grid/index.ts";
import { Button, SaveButton, useUnsavedChanges } from "../../../ui/controls.tsx";
import { useTyped } from "../../../ui/typing.ts";
import { normKeyFor } from "../keys.ts";
import { useNorms, useSchemaChange } from "../queries.ts";
import { useArrivals } from "./FieldGrid.tsx";
import {
  Deletion,
  errorsOf,
  Grid,
  LABELS,
  nameProperties,
  nameValues,
  newNameProperties,
  OtherError,
  renamed,
  translations,
  useFieldLock,
} from "./Grid.tsx";
import { EnvironmentsButton, READ_ONLY, useElsewhere } from "./ListGrid.tsx";
import { type FieldUser, normUsers, userName } from "./model.ts";
import { keyOf, namesToSend } from "./naming.ts";
import { useOffRules } from "./offRules.tsx";
import { pathTo } from "./place.ts";
import { useObject, useDeleting } from "./scope.ts";
import { useTry } from "./useTry.ts";

/** What can be typed for a norm. */
type Draft = NormUpdate;

const MESSAGES = "messages.";

const deedOf = (actions: Action<NormDeed>[], key: NormDeed) =>
  actions.find((one) => one.key === key)!;

/** The expression, its example, and the message in the language of the company. */
function ruleProperties(tenant: TenantAccess, readOnly: boolean, patternHelp: string): Property[] {
  const [own, ...others] = languagesOf(tenant);
  const common = { group: "rule", type: "text", readOnly, required: true } as const;
  const help = [t.norms.messageHelp, ...(others.length > 0 ? [t.norms.messageTranslations] : [])];
  return [
    {
      ...common,
      key: "pattern",
      label: t.norms.pattern,
      code: true,
      ...(!readOnly && { help: patternHelp }),
    },
    { ...common, key: "example", label: t.norms.example },
    {
      ...common,
      key: MESSAGES + own,
      label: t.norms.message,
      multiline: true,
      ...(!readOnly && { help: help.join(" ") }),
    },
  ];
}

const messageTranslations = (tenant: TenantAccess, readOnly: boolean) =>
  languagesOf(tenant)
    .slice(1)
    .map(
      (language: Language): Property => ({
        key: MESSAGES + language,
        label: t.norms.messageIn(languageName(language)),
        group: "translations",
        type: "text",
        multiline: true,
        readOnly,
      }),
    );

const valuesOf = ({ labels, pattern, example, messages }: Draft): Record<string, Value> => ({
  ...nameValues(labels),
  pattern,
  example,
  ...nameValues(messages, MESSAGES),
});

function changed(draft: Draft, key: string, value: Value): Draft {
  const labels = renamed(draft.labels, key, value);
  if (labels) return { ...draft, labels };
  const messages = renamed(draft.messages, key, value, MESSAGES);
  if (messages) return { ...draft, messages };
  return { ...draft, [key]: String(value ?? "") };
}

const groupsWith = (translated: Group[], tried: Group[]): Group[] => [
  { key: "general", label: t.objects.general },
  { key: "rule", label: t.norms.rule },
  ...tried,
  ...translated,
];

/** A norm that the tenant made: it can go once no field has it. */
export function NormGrid({ norm, actions }: { norm: Norm; actions: Action<NormDeed>[] }) {
  const [changing, deletion] = [deedOf(actions, "change"), deedOf(actions, "delete")];
  const { tenant, production, path, perform } = useTenant();
  const { scope, arrival } = useObject();
  const navigate = useNavigate();
  const lock = useFieldLock();
  const elsewhere = useElsewhere();
  const locked = Boolean(lock);
  const users = normUsers(scope, norm.key);
  const offRules = useOffRules(users, true);
  const { labels, example, messages } = norm;
  const { typed, draft, setTyped, sends, keeps } = useTyped<Draft>({
    labels,
    pattern: norm.pattern ?? "",
    example,
    messages,
  });
  const [done, setDone] = useState(arrival.notice ?? null);
  const [deleting, setDeleting] = useDeleting();
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(typed !== null, toSave);
  const goTo = useArrivals(leaving.leave);
  const tried = useTry(locked ? null : { pattern: draft.pattern });
  const url = `/schemas/norms/${norm.key}`;
  const save = useSchemaChange(
    (input: NormUpdate) => {
      sends(input);
      return perform(changing, "PUT", url, input);
    },
    () => {
      setDone(keeps() ? t.objects.saved : null);
    },
  );
  const remove = useSchemaChange(async () => {
    await perform(deletion, "DELETE", url);
    // Before the norms are read again: this one is not there any more.
    leaving.release();
    goTo(pathTo(scope.main.object), { notice: t.norms.deleted(named(norm.labels)) });
  });

  function openUser({ field, table }: FieldUser) {
    if (!table) return;
    void navigate(path(pathTo(table.object, { kind: "field", table: table.key, field: field.id })));
  }
  const properties: Property[] = [
    ...nameProperties(tenant, locked),
    { ...READ_ONLY, key: "key", label: t.objects.key },
    ...(users.length === 0 ? [{ ...READ_ONLY, key: "users", label: t.objects.usedBy }] : []),
    ...users.map(
      (user, index): Property => ({
        ...READ_ONLY,
        key: user.field.id,
        label: t.objects.usedBy,
        ...(user.table && { onOpen: () => openUser(user) }),
        // Once is enough.
        ...(index === users.length - 1 && !locked && { help: t.norms.stays(users.length) }),
      }),
    ),
    ...ruleProperties(tenant, locked, t.norms.sharedHelp),
    ...tried.properties,
    ...messageTranslations(tenant, locked),
  ];
  const errors = errorsOf(save.error, properties);
  if (save.error instanceof ApiError && save.error.field) {
    const { field, reason } = save.error;
    // Nothing to choose here: only the name can change.
    if (reason?.reason === "norm_exists") errors[field] = t.norms.nameTaken(reason.name);
  }
  return (
    <>
      <Grid
        form={toSave}
        subject={norm.key}
        // A copy is one of the same company.
        kind={t.norms.oneOf((production ?? tenant).name)}
        title={named(norm.labels)}
        lock={elsewhere ? t.norms.changeInCopy : lock}
        warning={offRules}
        done={done}
        groups={groupsWith(translations(tenant), tried.groups)}
        properties={properties}
        values={{
          ...valuesOf(draft),
          ...tried.values,
          key: norm.key,
          users: t.objects.noUser,
          ...Object.fromEntries(users.map((user) => [user.field.id, userName(scope, user)])),
        }}
        onChange={(key, value) => {
          if (tried.onChange(key, value)) return;
          setTyped(changed(draft, key, value));
          setDone(null);
        }}
        errors={errors}
        {...(!locked && { onSubmit: () => !save.isPending && save.mutate(draft) })}
        footer={
          elsewhere ? (
            <EnvironmentsButton />
          ) : (
            <>
              <OtherError error={save.error} properties={properties} />
              <SaveButton changed={typed !== null} busy={save.isPending} locked={locked} />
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
          name={named(norm.labels)}
          what={ownName(deletion.names)}
          error={remove.error}
          busy={remove.isPending}
          onConfirm={() => remove.mutate(undefined)}
          onClose={() => setDeleting(false)}
        >
          {t.norms.unused}
        </Deletion>
      )}
      {leaving.dialog}
    </>
  );
}

/** Asked for by a field most often: goes back to it, with what was typed there. */
export function NewNormGrid({ actions }: { actions: Action<NormDeed>[] }) {
  const adding = deedOf(actions, "add");
  const { tenant, production, path, perform } = useTenant();
  const { scope, arrival } = useObject();
  const { typing } = arrival;
  const origin = useOrigin();
  const lock = useFieldLock();
  const locked = Boolean(lock);
  const norms = useNorms().data;
  const [draft, setDraft] = useState<Draft>({
    labels: {} as Labels,
    pattern: "",
    example: "",
    messages: {} as Labels,
  });
  const [touched, setTouched] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(touched || Boolean(typing?.changed), toSave);
  const goTo = useArrivals(leaving.leave);
  const tried = useTry(locked ? null : { pattern: draft.pattern });
  const key = keyOf(draft.labels, norms?.map((norm) => norm.key) ?? [], normKeyFor);
  const { object } = scope.main;
  const add = useSchemaChange(
    async ({ labels, ...rest }: Draft) => {
      const input: NormInput = {
        ...(key && { key }),
        labels: namesToSend(tenant, labels, LABELS),
        ...rest,
      };
      return perform<Norm>(adding, "POST", "/schemas/norms", input);
    },
    ({ key: norm, labels }) => {
      leaving.release();
      const name = named(labels);
      if (typing) {
        goTo(pathTo(typing.object, typing.place), {
          notice: t.norms.created(name),
          typing: { ...typing, draft: { ...typing.draft, norm }, changed: true },
        });
      } else {
        goTo(pathTo(object, { kind: "norm", norm }), { notice: t.norms.createdAlone(name) });
      }
    },
  );
  const properties: Property[] = [
    ...newNameProperties(tenant, locked),
    { ...READ_ONLY, key: "key", label: t.objects.key },
    ...ruleProperties(tenant, locked, t.norms.patternHelp),
    ...tried.properties,
    ...messageTranslations(tenant, locked),
  ];
  return (
    <>
      <Grid
        form={toSave}
        subject="new"
        making
        kind={t.norms.oneOf((production ?? tenant).name)}
        title={t.norms.add}
        lock={lock}
        groups={groupsWith(translations(tenant), tried.groups)}
        properties={properties}
        values={{ ...valuesOf(draft), ...tried.values, key }}
        onChange={(property, value) => {
          if (tried.onChange(property, value)) return;
          setDraft(changed(draft, property, value));
          setTouched(true);
        }}
        errors={errorsOf(add.error, properties)}
        onSubmit={() => {
          if (!add.isPending && !locked) add.mutate(draft);
        }}
        footer={
          <>
            <OtherError error={add.error} properties={properties} />
            <Button type="submit" primary locked={locked} busy={add.isPending}>
              {ownName(adding.names)}
            </Button>
            <Button
              onClick={() => {
                // Nothing typed in the field is lost.
                if (typing) leaving.release();
                if (!typing && origin) return leaving.leave(path(origin));
                goTo(pathTo(object, typing?.place), typing?.changed ? { typing } : {});
              }}
            >
              {t.common.cancel}
            </Button>
          </>
        }
      />
      {leaving.dialog}
    </>
  );
}
