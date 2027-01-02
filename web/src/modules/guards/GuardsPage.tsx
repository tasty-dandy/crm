import { type ReactNode, useContext, useMemo, useRef, useState } from "react";
import { Link, Navigate, useLocation, useParams, useSearchParams } from "react-router";
import { ApiError } from "../../api/error.ts";
import type { Action } from "../../api/types/Action.ts";
import type { GuardDeed } from "../../api/types/GuardDeed.ts";
import type { GuardDetail } from "../../api/types/GuardDetail.ts";
import type { GuardGroup } from "../../api/types/GuardGroup.ts";
import type { GuardInput } from "../../api/types/GuardInput.ts";
import type { GuardOutcome } from "../../api/types/GuardOutcome.ts";
import type { GuardRecord } from "../../api/types/GuardRecord.ts";
import type { GuardUpdate } from "../../api/types/GuardUpdate.ts";
import type { Labels } from "../../api/types/Labels.ts";
import type { WorkflowWithGuard } from "../../api/types/WorkflowWithGuard.ts";
import { Modules } from "../../core/module.ts";
import { SettingsLockNote, SettingsLockText } from "../../core/SettingsLock.tsx";
import { useOrigin } from "../../core/origin.ts";
import { useTenant } from "../../core/tenant.ts";
import { Uses } from "../../core/Uses.tsx";
import { culture, t } from "../../i18n/index.ts";
import { problemOf, textOf } from "../../i18n/messages.ts";
import { named, ownName } from "../../i18n/names.ts";
import type { Property } from "../../property-grid/index.ts";
import {
  BackLink,
  Button,
  Dialog,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  LockNote,
  Opener,
  SaveButton,
  usePageTitle,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { useSettled } from "../../ui/useSettled.ts";
import { useTyping } from "../../ui/typing.ts";
import { SearchBox } from "../records/SearchBox.tsx";
import { valueKeyFor } from "../schemas/keys.ts";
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
} from "../schemas/objects/Grid.tsx";
import { Layout } from "../schemas/objects/Layout.tsx";
import { objectsOf } from "../schemas/objects/model.ts";
import { keyOf, namesToSend } from "../schemas/objects/naming.ts";
import { lastModule } from "../schemas/objects/lastModule.ts";
import { ModuleSide } from "../schemas/objects/ModuleSide.tsx";
import { useData } from "../schemas/objects/ObjectsPage.tsx";
import { useStructure } from "../schemas/objects/queries.ts";
import { useWorkflowsWithGuard } from "../workflows/queries.ts";
import { recordsText } from "../workflows/words.ts";
import { Group } from "./Conditions.tsx";
import {
  draftOf,
  type GroupDraft,
  groupOf,
  isComplete,
  type Known,
  sentence,
  typeOf,
} from "./definition.ts";
import {
  useCount,
  useFound,
  useGuardActions,
  useGuardChange,
  useGuards,
  useKnown,
  useLeaving,
  useOutcome,
} from "./queries.ts";
import { type Returned, type RoundTrip, roundTripOf } from "./roundTrip.ts";
import "./guards.css";
import { useDeleting } from "../schemas/objects/scope.ts";

const GUARDS = "objets/guards";

const deedOf = (actions: Action<GuardDeed>[], key: GuardDeed) =>
  actions.find((one) => one.key === key)!;

interface Loaded {
  guards: GuardDetail[];
  known: Known;
  actions: Action<GuardDeed>[];
  /** Type of record of the module beside them, if it has one. */
  usual: string | undefined;
  /** What can be opened besides them. */
  side: ReactNode;
}

/** Why the guards can only be read, by this person or for now. */
function useGuardLock(): ReactNode {
  const { tenant, can } = useTenant();
  if (!can("guards.write")) {
    return (
      <>
        <strong>{t.common.readOnly}</strong> {t.common.askAccess(t.guards.toEdit, tenant.name)}
      </>
    );
  }
  return tenant.settings_locked && <SettingsLockText />;
}

/** Loads what the screen of the objects needs to show guards instead of one of them. */
function Frame({ children }: { children: (loaded: Loaded) => ReactNode }) {
  const { tenant } = useTenant();
  const [params] = useSearchParams();
  const { data, waiting } = useData();
  const guards = useGuards();
  const known = useKnown();
  const actions = useGuardActions();
  if (!data) return waiting;
  if (!guards.data || !known.data || !actions.data) {
    const error = guards.error ?? known.error ?? actions.error;
    if (!error) return <Loading />;
    return (
      <LoadFailure
        error={error}
        retry={() => {
          void guards.refetch();
          void actions.refetch();
          known.refetch();
        }}
      />
    );
  }
  // They are of no module: the one where someone was stays beside them.
  const module = lastModule(tenant.id, data, roundTripOf(params)?.object);
  const { data: kinds } = known;
  const usual = objectsOf(data.structure).find(
    ({ block, object }) => block === module && typeOf(kinds, object),
  )?.object;
  const side = <ModuleSide structure={data.structure} modules={data.modules} module={module} />;
  return children({
    guards: guards.data,
    known: known.data,
    actions: actions.data,
    usual,
    side,
  });
}

/** Those of the company, by type of record. */
export function GuardList() {
  usePageTitle(t.guards.title);
  return <Frame>{(loaded) => <List {...loaded} />}</Frame>;
}

function List({ guards, known, side }: Loaded) {
  const { pathname } = useLocation();
  const texts = t.guards;
  const { tenant, path, can } = useTenant();
  const locked = Boolean(useGuardLock());
  const create = (
    <LinkButton primary writes locked={locked} to={path(`${GUARDS}/nouveau`)}>
      <Icon name="plus" /> {texts.create}
    </LinkButton>
  );
  return (
    <Layout side={side} path={pathname}>
    <div className="guards-center stack">
      {can("guards.write") ? (
        <SettingsLockNote />
      ) : (
        <LockNote title={t.common.readOnly}>
          {t.common.askAccess(texts.toEdit, tenant.name)}
        </LockNote>
      )}
      <div className="row apart">
        <h2>{texts.title}</h2>
        {guards.length > 0 && create}
      </div>
      {guards.length === 0 ? (
        <div className="card centered">
          <h3>{texts.none}</h3>
          <p className="muted">{texts.intro}</p>
          {create}
        </div>
      ) : (
        <p className="muted">{texts.intro}</p>
      )}
      {known.types.map((type) => {
        const ours = guards
          .filter(({ object }) => object === type.object)
          .toSorted((a, b) => named(a.labels).localeCompare(named(b.labels), culture));
        if (ours.length === 0) return null;
        return (
          <section key={type.object} className="stack tight" aria-label={named(type.many)}>
            <h3>{named(type.many)}</h3>
            <ul className="stack tight">
              {ours.map(({ id, labels, definition, used_by, problem }) => (
                <li key={id} className="card row apart opens">
                  <span className="lines grow">
                    <strong>
                      <Opener to={path(`${GUARDS}/${id}`)}>{named(labels)}</Opener>
                    </strong>
                    <span className="muted">{sentence(known, type, definition)}</span>
                    {problem && (
                      <span className="error">{textOf(problem) ?? t.common.unexpected}</span>
                    )}
                  </span>
                  <span className="chip">{texts.uses(used_by.length)}</span>
                </li>
              ))}
            </ul>
          </section>
        );
      })}
    </div>
    </Layout>
  );
}

export function NewGuard() {
  const [params] = useSearchParams();
  const { path } = useTenant();
  const locked = Boolean(useGuardLock());
  usePageTitle(t.guards.create);
  if (locked) return <Navigate to={path(GUARDS)} replace />;
  return (
    <Frame>
      {(loaded) => {
        const trip = roundTripOf(params);
        const known = trip && typeOf(loaded.known, trip.object) ? trip : null;
        return <Create {...loaded} trip={known} />;
      }}
    </Frame>
  );
}

export function EditGuard() {
  const { id } = useParams();
  const [params] = useSearchParams();
  const { path } = useTenant();
  return (
    <Frame>
      {(loaded) => {
        const guard = loaded.guards.find((one) => one.id === id);
        // Someone may have deleted it. Its type may come from a module that is gone.
        if (!guard || !typeOf(loaded.known, guard.object)) {
          return <Navigate to={path(GUARDS)} replace />;
        }
        return <Edit key={guard.id} {...loaded} guard={guard} trip={roundTripOf(params)} />;
      }}
    </Frame>
  );
}

/** Where someone comes from, and goes back to. */
function Return({ trip, children }: { trip: RoundTrip; children: string }) {
  const { path } = useTenant();
  return (
    <>
      <BackLink to={path(trip.back)}>{trip.from}</BackLink>
      <p className="banner info">{children}</p>
    </>
  );
}

const EMPTY: GroupDraft = { matching: "all", conditions: [] };
const NO_OTHER = "";

const line = { group: "general", type: "text", readOnly: true } as const;

function Create({ guards, known, actions, usual, side, trip }: Loaded & { trip: RoundTrip | null }) {
  const texts = t.guards;
  const { tenant, production, path, perform } = useTenant();
  const adding = deedOf(actions, "add");
  const origin = useOrigin();
  const [labels, setLabels] = useState<Labels>({});
  const [object, setObject] = useState(trip?.object ?? usual ?? known.types[0]!.object);
  const [other, setOther] = useState<string | null>(trip?.other ?? null);
  const [draft, setDraft] = useState(EMPTY);
  const about = typeOf(known, object)!;
  const definition = groupOf(about, draft);
  const typed = Object.values(labels).some((name) => name.trim());
  const toSave = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(typed || draft !== EMPTY, toSave);
  const key = keyOf(
    labels,
    guards.map((guard) => guard.key),
    valueKeyFor,
  );
  const save = useGuardChange(
    async () => {
      const input: GuardInput = {
        labels: namesToSend(tenant, labels, LABELS),
        object,
        other,
        definition,
        ...(key && { key }),
      };
      return perform<GuardDetail>(adding, "POST", "/guards", input);
    },
    {
      onSaved: unsaved.release,
      onDone: (made) => {
        const state: Returned = { guard: made.key };
        if (trip) unsaved.leave(path(trip.back), { replace: true, state });
        else unsaved.leave(path(`${GUARDS}/${made.id}`), { replace: true });
      },
    },
  );
  const fixed = trip !== null;
  const records = known.types.filter((type) => !type.is_event && !type.is_row);
  // A setting may know several things that the guard can be about.
  const possible = trip
    ? known.types.filter(({ object }) => object === trip.object || trip.also?.includes(object))
    : known.types;
  const chosen = possible.length === 1;
  const properties: Property[] = [
    ...newNameProperties(tenant, false),
    { ...line, key: "key", label: t.objects.key },
    {
      key: "object",
      label: texts.object,
      group: "general",
      type: "choice",
      choices: possible.map((type) => ({ value: type.object, label: named(type.one) })),
      required: true,
      readOnly: chosen,
      help: texts.objectHelp,
    },
    {
      key: "other",
      label: texts.other,
      group: "general",
      type: "choice",
      choices: [
        { value: NO_OTHER, label: texts.noOther },
        ...records.map((type) => ({ value: type.object, label: named(type.one) })),
      ],
      required: true,
      readOnly: fixed,
      help: texts.otherHelp,
    },
  ];
  const back = path(trip?.back ?? origin ?? GUARDS);
  return (
    <>
      <Screen
        form={toSave}
        title={texts.create}
        kind={texts.kind((production ?? tenant).name)}
        subject="new"
        above={
          trip && <Return trip={trip}>{texts.comeBack(trip.from)}</Return>
        }
        known={known}
        side={side}
        object={object}
        other={other}
        draft={draft}
        definition={definition}
        onDraft={(next) => {
          setDraft(next);
          // What was wrong may no longer be, nor be at the same place.
          if (save.error) save.reset();
        }}
        saved={null}
        properties={properties}
        groups={[{ key: "general", label: t.objects.general }, ...newTranslations(tenant)]}
        values={{
          ...nameValues(labels),
          key: key || null,
          object: chosen ? named(about.one) : object,
          other: fixed
            ? named((other && typeOf(known, other)?.one) || {}) || texts.noOther
            : (other ?? NO_OTHER),
        }}
        onChange={(name, value) => {
          const next = renamed(labels, name, value);
          if (next) setLabels(next);
          else {
            // What was on the former type of record means nothing any more.
            if (name === "object") setObject(String(value));
            if (name === "other") setOther(value ? String(value) : null);
            setDraft(EMPTY);
          }
        }}
        error={save.error}
        onSubmit={() => save.mutate()}
        buttons={
          <>
            <Button type="submit" primary busy={save.isPending}>
              {trip ? texts.createAndReturn : ownName(adding.names)}
            </Button>
            <LinkButton to={back}>{t.common.cancel}</LinkButton>
          </>
        }
      />
      {unsaved.dialog}
    </>
  );
}

const same = (one: unknown, other: unknown) => JSON.stringify(one) === JSON.stringify(other);

function Edit({
  known,
  actions,
  side,
  guard,
  trip,
}: Loaded & { guard: GuardDetail; trip: RoundTrip | null }) {
  const texts = t.guards;
  const { tenant, production, path, perform } = useTenant();
  const changing = deedOf(actions, "change");
  const lock = useGuardLock();
  const locked = Boolean(lock);
  usePageTitle(named(guard.labels));
  const about = typeOf(known, guard.object)!;
  const [labels, setLabels] = useState(guard.labels);
  const [draft, setDraft] = useState(() => draftOf(guard.definition));
  const definition = groupOf(about, draft);
  const changed = !same(definition, guard.definition);
  const touched = changed || !same(labels, guard.labels);
  const toSave = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(touched, toSave);
  const [asking, setAsking] = useState<"save" | null>(null);
  const [asksDelete, setAsksDelete] = useDeleting();
  const [saved, setSaved] = useState(false);
  const inProgress = useWorkflowsWithGuard(guard.key);
  const names = useTyping(labels, setLabels);
  const conditions = useTyping(draft, setDraft);
  const save = useGuardChange(
    (input: GuardUpdate) => {
      names.sends(labels);
      conditions.sends(draft);
      return perform<GuardDetail>(changing, "PUT", `/guards/${guard.id}`, input);
    },
    {
      onSaved: () => setAsking(null),
      // As the server wrote it: nothing is left to save, but for what was typed since.
      onDone: ({ labels, definition }) => {
        const all = [names.keeps(labels), conditions.keeps(draftOf(definition))].every(Boolean);
        setSaved(all);
      },
    },
  );
  const send = () => save.mutate({ labels, definition });
  const properties: Property[] = [
    ...nameProperties(tenant, locked),
    { ...line, key: "key", label: t.objects.key },
    { ...line, key: "object", label: texts.object },
    ...(guard.other ? [{ ...line, key: "other", label: texts.other }] : []),
  ];
  return (
    <>
      <Screen
        form={toSave}
        title={named(guard.labels)}
        kind={texts.kind((production ?? tenant).name)}
        subject={guard.id}
        above={trip && <Return trip={trip}>{texts.waiting(trip.from)}</Return>}
        lock={lock}
        warning={guard.problem ? (textOf(guard.problem) ?? t.common.unexpected) : undefined}
        done={saved && !changed ? texts.saved : null}
        known={known}
        side={side}
        object={guard.object}
        other={guard.other}
        draft={draft}
        definition={definition}
        onDraft={(next) => {
          setDraft(next);
          // What was wrong may no longer be, nor be at the same place.
          if (save.error) save.reset();
        }}
        saved={changed ? null : guard.key}
        properties={properties}
        groups={[{ key: "general", label: t.objects.general }, ...translations(tenant)]}
        values={{
          ...nameValues(labels),
          key: guard.key,
          object: named(about.one),
          other: guard.other && named(typeOf(known, guard.other)?.one ?? {}),
        }}
        onChange={(name, value) => {
          setSaved(false);
          setLabels(renamed(labels, name, value) ?? labels);
        }}
        uses={
          guard.used_by.length > 0 ? <Uses uses={guard.used_by} /> : <span>{texts.uses(0)}</span>
        }
        error={asking === "save" ? null : save.error}
        onSubmit={() => {
          setSaved(false);
          // Everything that uses it follows at once.
          const used = guard.used_by.length > 0 || (inProgress.data?.length ?? 0) > 0;
          if (used && changed) setAsking("save");
          else send();
        }}
        buttons={
          <>
            <SaveButton changed={touched} busy={save.isPending} />
            <Button danger onClick={() => setAsksDelete(true)}>{t.common.delete}</Button>
          </>
        }
      />
      {asking === "save" && (
        <Change
          guard={guard}
          action={changing}
          inProgress={inProgress.data ?? []}
          definition={definition}
          busy={save.isPending}
          error={save.error}
          onConfirm={send}
          onClose={() => setAsking(null)}
        />
      )}
      {asksDelete && (
        <Delete
          guard={guard}
          action={deedOf(actions, "delete")}
          onClose={() => setAsksDelete(false)}
          onDeleted={unsaved.release}
          onDone={() => unsaved.leave(path(trip?.back ?? GUARDS), { replace: true })}
        />
      )}
      {unsaved.dialog}
    </>
  );
}

/** Before a guard that something uses is changed. */
function Change({
  guard,
  action,
  inProgress,
  definition,
  busy,
  error,
  onConfirm,
  onClose,
}: {
  guard: GuardDetail;
  action: Action<GuardDeed>;
  /** The workflows whose records in progress look at it. */
  inProgress: WorkflowWithGuard[];
  definition: GuardGroup;
  busy: boolean;
  error: unknown;
  onConfirm: () => void;
  onClose: () => void;
}) {
  const texts = t.guards;
  const { object, other } = guard;
  // Those that depend on another record cannot be counted, nor what is not a record.
  const type = useKnown().data?.types.find((one) => one.object === object);
  const counted = type !== undefined && !type.is_event && !type.is_row;
  const asked = (group: GuardGroup) =>
    other === null && counted && isComplete(group) ? { object, definition: group } : null;
  const before = useCount(asked(guard.definition)).data;
  const after = useCount(asked(definition)).data;
  return (
    <Dialog title={texts.changeUsed(named(guard.labels))} onClose={onClose}>
      {before && after && <p>{texts.beforeAfter(before.met, after.met)}</p>}
      <p>{texts.changeUsedHelp}</p>
      <Uses uses={guard.used_by} />
      <Leaving guard={guard} definition={definition} />
      {inProgress.length > 0 && <InProgress workflows={inProgress} />}
      <ErrorNote error={error} />
      <div className="row">
        <Button primary busy={busy} onClick={onConfirm}>
          {ownName(action.names)}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}

/** The records that would no longer have the specializations that use it. */
function Leaving({ guard, definition }: { guard: GuardDetail; definition: GuardGroup }) {
  const specializations = guard.used_by.filter(({ object }) => object === "linked_table");
  const leaving = useLeaving(
    specializations.length > 0 && isComplete(definition) ? { id: guard.id, definition } : null,
  ).data;
  const objects = objectsOf(useStructure().data ?? { blocks: [], tables: [], links: [] });
  if (!leaving) return null;
  const records = recordsText(
    leaving,
    objects.find((one) => one.object === guard.object),
  );
  return specializations.map(({ id, labels }) => (
    <p key={id}>{t.linked.leaving(records, named(labels), leaving === 1)}</p>
  ));
}

/** The records that a change of a guard concerns at once. */
function InProgress({ workflows }: { workflows: WorkflowWithGuard[] }) {
  const objects = objectsOf(useStructure().data ?? { blocks: [], tables: [], links: [] });
  return (
    <>
      <p>{t.workflows.guardInUse}</p>
      <ul className="stack tight">
        {workflows.map(({ id, labels, object, records }) => (
          <li key={id}>
            {t.workflows.usedIn(
              named(labels),
              recordsText(
                records,
                objects.find((one) => one.object === object),
              ),
            )}
          </li>
        ))}
      </ul>
    </>
  );
}

function Delete({
  guard,
  action,
  onClose,
  onDeleted,
  onDone,
}: {
  guard: GuardDetail;
  action: Action<GuardDeed>;
  onClose: () => void;
  onDeleted: () => void;
  onDone: () => void;
}) {
  const texts = t.guards;
  const { perform } = useTenant();
  const remove = useGuardChange(() => perform<void>(action, "DELETE", `/guards/${guard.id}`), {
    onSaved: onDeleted,
    onDone,
  });
  const name = named(guard.labels);
  if (guard.used_by.length > 0) {
    return (
      <Dialog title={texts.kept(name)} onClose={onClose}>
        <p>{texts.reliedOn}</p>
        <Uses uses={guard.used_by} />
        <p className="muted">{texts.chooseAnother}</p>
        <div className="row">
          <Button onClick={onClose}>{t.common.close}</Button>
        </div>
      </Dialog>
    );
  }
  return (
    <Deletion
      name={name}
      what={ownName(action.names)}
      error={remove.error}
      busy={remove.isPending}
      onConfirm={() => remove.mutate()}
      onClose={onClose}
    >
      {texts.uses(0)}.
    </Deletion>
  );
}

type GridProps = Parameters<typeof Grid>[0];

/** The conditions, and beside them what they give. */
function Screen({
  above,
  known,
  side,
  object,
  other,
  draft,
  definition,
  onDraft,
  saved,
  uses,
  error,
  buttons,
  properties,
  groups,
  onSubmit,
  ...grid
}: Omit<GridProps, "footer" | "errors"> & {
  above?: ReactNode;
  known: Known;
  side: ReactNode;
  object: string;
  other: string | null;
  draft: GroupDraft;
  definition: GuardGroup;
  onDraft: (draft: GroupDraft) => void;
  /** Key of the guard, if it is saved as it is shown. */
  saved: string | null;
  uses?: ReactNode;
  error: unknown;
  buttons: ReactNode;
}) {
  const texts = t.guards;
  const { can } = useTenant();
  const { pathname } = useLocation();
  const type = typeOf(known, object)!;
  const one = named(type.one).toLocaleLowerCase();
  const canTry = other === null && !type.is_event && !type.is_row;
  const now = JSON.stringify(definition);
  const text = useSettled(now);
  const asked = useMemo(() => {
    const definition = JSON.parse(text) as GuardGroup;
    // Without the other record, nothing can be tried, nor without the event.
    return isComplete(definition) && canTry && can(type.read)
      ? { object, definition }
      : null;
    // oxlint-disable-next-line react/exhaustive-deps -- the rights do not change while it is open
  }, [text, object, other]);
  const [record, setRecord] = useState<GuardRecord | null>(null);
  const [of, setOf] = useState(object);
  if (of !== object) {
    setOf(object);
    setRecord(null);
  }
  const tried = useOutcome(asked, record?.id ?? null);
  // While it is typed, the marks would be those of other conditions.
  const outcome = record && now === text ? tried.data : undefined;
  const more: Property[] = [
    {
      key: "met",
      label: texts.whoMeets,
      group: "result",
      type: "custom",
      render: () =>
        type.is_event ? (
          <span>{texts.noTrialOfEvent}</span>
        ) : type.is_row ? (
          <span>{texts.noTrialOfRow}</span>
        ) : other !== null ? (
          <span>{texts.noTrialWithOther}</span>
        ) : !can(type.read) ? (
          <span>{texts.cannotSee}</span>
        ) : asked ? (
          <Met asked={asked} saved={saved} />
        ) : (
          <span>{texts.incomplete}</span>
        ),
    },
    // Without the other record, nothing can be tried: its group is not there either.
    ...(canTry
      ? [
          {
            key: "try",
            label: texts.tryOn(one),
            group: "try",
            type: "custom",
            render: () =>
              !can(type.read) ? (
                <span>{texts.cannotSee}</span>
              ) : (
                <Trial
                  object={object}
                  label={texts.search(one)}
                  record={record}
                  onChoose={setRecord}
                  outcome={outcome}
                  error={asked && tried.error}
                />
              ),
          } satisfies Property,
        ]
      : []),
    ...(uses
      ? [
          {
            key: "uses",
            label: texts.usedBy,
            group: "usage",
            type: "custom",
            render: () => uses,
          } satisfies Property,
        ]
      : []),
  ];
  const all = [...properties, ...more];
  const field = error instanceof ApiError ? (error.field ?? "") : "";
  const readOnly = Boolean(grid.lock);
  return (
    <Layout
      side={side}
      path={pathname}
      grid={() => (
        <Grid
          {...grid}
          properties={all}
          groups={[
            ...groups,
            { key: "result", label: texts.result },
            ...(canTry ? [{ key: "try", label: texts.trial }] : []),
            ...(uses ? [{ key: "usage", label: t.objects.usage }] : []),
          ]}
          errors={errorsOf(error, properties)}
          {...(!readOnly && { onSubmit })}
          footer={
            !readOnly && (
              <>
                {/* Those about the conditions are next to them. The first one is far away. */}
                {field.startsWith("definition") ? (
                  <p className="error">
                    {problemOf(error, "definition") ?? texts.seeConditions}
                  </p>
                ) : (
                  <OtherError error={error} properties={properties} />
                )}
                {buttons}
              </>
            )
          }
        />
      )}
    >
      <div className="guards-center stack">
        {above}
        <h2>{grid.title}</h2>
        <div className="card stack">
          <Group
            known={known}
            about={type}
            one={one}
            other={other}
            draft={draft}
            onChange={onDraft}
            path="definition"
            readOnly={readOnly}
            error={error}
            outcome={outcome}
          />
        </div>
        {!type.is_event && !type.is_row && <p className="muted">{texts.whatCounts}</p>}
      </div>
    </Layout>
  );
}

function Met({
  asked,
  saved,
}: {
  asked: { object: string; definition: GuardGroup };
  saved: string | null;
}) {
  const { path } = useTenant();
  const count = useCount(asked);
  const list = useContext(Modules)
    .map(({ objects }) => objects?.[asked.object]?.list)
    .find(Boolean);
  if (count.error) return <ErrorNote error={count.error} />;
  if (!count.data) return <Loading />;
  const { met, total } = count.data;
  return (
    <output className={count.isPlaceholderData ? "lines stale" : "lines"}>
      <strong>{t.guards.count(met, total)}</strong>
      {saved && list && (
        <Link to={path(`${list}?guard=${encodeURIComponent(saved)}`)}>{t.guards.seeThem}</Link>
      )}
    </output>
  );
}

/** Chooses a record. The conditions then tell whether it meets them. */
function Trial({
  object,
  label,
  record,
  onChoose,
  outcome,
  error,
}: {
  object: string;
  label: string;
  record: GuardRecord | null;
  onChoose: (record: GuardRecord | null) => void;
  outcome: GuardOutcome | undefined;
  error: unknown;
}) {
  if (!record) return <Search object={object} label={label} onChoose={onChoose} />;
  return (
    <div className="lines">
      <span className="guard-tried">
        <strong>{record.name}</strong>
        <button type="button" className="link" onClick={() => onChoose(null)}>
          {t.common.change}
        </button>
      </span>
      {error ? (
        <ErrorNote error={error} />
      ) : (
        outcome && (
          <output className={outcome.met ? "guard-result met" : "guard-result"}>
            {outcome.met ? `✓ ${t.guards.met}` : `✕ ${t.guards.notMet}`}
          </output>
        )
      )}
    </div>
  );
}

function Search({
  object,
  label,
  onChoose,
}: {
  object: string;
  label: string;
  onChoose: (record: GuardRecord) => void;
}) {
  const [search, setSearch] = useState("");
  const found = useFound(object, search);
  return (
    <div className="guard-search">
      <SearchBox label={label} value={search} onChange={setSearch} />
      {found.error ? (
        <ErrorNote error={found.error} />
      ) : !found.data ? (
        <Loading />
      ) : found.data.length === 0 ? (
        <span>{t.guards.noMatch}</span>
      ) : (
        <ul className={found.isPlaceholderData ? "stale" : undefined}>
          {found.data.map((record) => (
            <li key={record.id}>
              <button type="button" onClick={() => onChoose(record)}>
                {record.name}
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
