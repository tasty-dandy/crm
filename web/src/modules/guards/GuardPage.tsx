import { type ReactNode, useContext, useEffect, useMemo, useState } from "react";
import { Link, Navigate, useParams, useSearchParams } from "react-router";
import type { GuardDetail } from "../../api/types/GuardDetail.ts";
import type { GuardGroup } from "../../api/types/GuardGroup.ts";
import type { GuardInput } from "../../api/types/GuardInput.ts";
import type { GuardUpdate } from "../../api/types/GuardUpdate.ts";
import type { Labels } from "../../api/types/Labels.ts";
import type { Usage } from "../../api/types/Usage.ts";
import { languagesOf } from "../../core/languages.ts";
import { Modules } from "../../core/module.ts";
import { isAboutNames, NameInputs } from "../../core/NameInputs.tsx";
import { useTenant } from "../../core/tenant.ts";
import { ApiError } from "../../api/error.ts";
import { t } from "../../i18n/index.ts";
import { problemOf, textOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import {
  BackLink,
  Button,
  Dialog,
  ErrorNote,
  LoadFailure,
  Loading,
  Select,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { valueKeyFor } from "../schemas/keys.ts";
import { keyOf, namesToSend } from "../schemas/objects/naming.ts";
import { Group } from "./Conditions.tsx";
import { draftOf, type GroupDraft, groupOf, isComplete, type Known, newField, typeOf } from "./definition.ts";
import { GuardLockNote, useGuardLock } from "./GuardList.tsx";
import { useCount, useGuardChange, useGuards, useKnown } from "./queries.ts";
import { type Returned, type RoundTrip, roundTripOf } from "./roundTrip.ts";
import { Trial } from "./Trial.tsx";
import "./guards.css";

interface Loaded {
  guards: GuardDetail[];
  known: Known;
}

export function NewGuard() {
  const [params] = useSearchParams();
  const { path } = useTenant();
  const locked = useGuardLock();
  usePageTitle(t.guards.create);
  if (locked) return <Navigate to={path("guards")} replace />;
  return (
    <WithGuards>
      {(loaded) => {
        const trip = roundTripOf(params);
        const known = trip && typeOf(loaded.known, trip.object) ? trip : null;
        return <Create {...loaded} trip={known} />;
      }}
    </WithGuards>
  );
}

export function EditGuard() {
  const { id } = useParams();
  const { path } = useTenant();
  return (
    <WithGuards>
      {(loaded) => {
        const guard = loaded.guards.find((one) => one.id === id);
        // Someone may have deleted it. Its type may come from a module that is gone.
        if (!guard || !typeOf(loaded.known, guard.object)) {
          return <Navigate to={path("guards")} replace />;
        }
        return <Edit key={guard.id} {...loaded} guard={guard} />;
      }}
    </WithGuards>
  );
}

function WithGuards({ children }: { children: (loaded: Loaded) => ReactNode }) {
  const guards = useGuards();
  const known = useKnown();
  if (guards.data && known.data) return children({ guards: guards.data, known: known.data });
  const error = guards.error ?? known.error;
  if (!error) return <Loading />;
  return (
    <LoadFailure
      error={error}
      retry={() => {
        void guards.refetch();
        known.refetch();
      }}
    />
  );
}

function Create({ guards, known, trip }: Loaded & { trip: RoundTrip | null }) {
  const texts = t.guards;
  const { tenant, path, api } = useTenant();
  const first = trip?.object ?? known.types[0]!.object;
  const [labels, setLabels] = useState<Labels>({});
  const [object, setObject] = useState(first);
  const [other, setOther] = useState<string | null>(trip?.other ?? null);
  const start = (of: string): GroupDraft => ({ matching: "all", conditions: [newField(known, of)] });
  const [initial, setInitial] = useState(() => start(first));
  const [draft, setDraft] = useState(initial);
  const definition = groupOf(known, object, draft);
  const typed = Object.values(labels).some((name) => name.trim());
  const unsaved = useUnsavedChanges(typed || draft !== initial);
  const key = keyOf(labels, guards.map((guard) => guard.key), valueKeyFor);
  const save = useGuardChange(
    async () => {
      const input: GuardInput = {
        labels: namesToSend(tenant, labels, "labels."),
        object,
        other,
        definition,
        ...(key && { key }),
      };
      return api<GuardDetail>("POST", "/guards", input);
    },
    {
      onSaved: unsaved.release,
      onDone: (made) => {
        const state: Returned = { guard: made.key };
        if (trip) unsaved.leave(path(trip.back), { replace: true, state });
        else unsaved.leave(path(`guards/${made.id}`), { replace: true });
      },
    },
  );
  const englishAsked = !languagesOf(tenant).includes("en");
  return (
    <>
      <Frame
        title={texts.create}
        back={trip ? path(trip.back) : path("guards")}
        from={trip ? trip.from : texts.title}
        note={trip && <p className="banner info">{texts.comeBack(trip.from)}</p>}
        known={known}
        object={object}
        other={other}
        definition={definition}
        seen={null}
        onSubmit={() => save.mutate()}
        actions={
          <>
            <Button type="submit" primary busy={save.isPending}>
              {trip ? texts.createAndReturn : texts.submit}
            </Button>
            <Link className="button secondary" to={trip ? path(trip.back) : path("guards")}>
              {t.common.cancel}
            </Link>
          </>
        }
        error={save.error}
      >
        <NameInputs
          value={labels}
          onChange={setLabels}
          error={save.error}
          placeholder={texts.example}
        />
        {englishAsked && (
          <TextInput
            label={t.objects.englishName}
            help={t.objects.englishHelp}
            required
            autoComplete="off"
            value={labels.en ?? ""}
            onChange={(en) => setLabels({ ...labels, en })}
            error={problemOf(save.error, "labels.en")}
          />
        )}
        {key && <p className="muted">{t.objects.key + t.common.colon + key}</p>}
        <Select
          label={texts.object}
          value={object}
          disabled={trip !== null}
          options={known.types.map((type) => ({ value: type.object, label: named(type.many) }))}
          onChange={(chosen) => {
            setObject(chosen);
            const fresh = start(chosen);
            setInitial(fresh);
            setDraft(fresh);
          }}
        />
        <Select
          label={texts.other}
          help={texts.otherHelp}
          value={other ?? ""}
          disabled={trip !== null}
          options={[
            { value: "", label: texts.noOther },
            ...known.types.map((type) => ({ value: type.object, label: named(type.one) })),
          ]}
          onChange={(chosen) => {
            setOther(chosen || null);
            // What was compared with the former one means nothing any more.
            setDraft(start(object));
          }}
        />
        <Group
          known={known}
          object={object}
          other={other}
          draft={draft}
          onChange={setDraft}
          path="definition"
          readOnly={false}
          error={save.error}
        />
      </Frame>
      {unsaved.dialog}
    </>
  );
}

const same = (one: unknown, other: unknown) => JSON.stringify(one) === JSON.stringify(other);

function Edit({ known, guard }: Loaded & { guard: GuardDetail }) {
  const texts = t.guards;
  const { path, api } = useTenant();
  const locked = useGuardLock();
  usePageTitle(named(guard.labels));
  const [labels, setLabels] = useState(guard.labels);
  const [draft, setDraft] = useState(() => draftOf(guard.definition));
  const definition = groupOf(known, guard.object, draft);
  const changed = !same(definition, guard.definition);
  const unsaved = useUnsavedChanges(changed || !same(labels, guard.labels));
  const [asking, setAsking] = useState<"save" | "delete" | null>(null);
  const [saved, setSaved] = useState(false);
  const save = useGuardChange(
    (input: GuardUpdate) => api<GuardDetail>("PUT", `/guards/${guard.id}`, input),
    { onSaved: () => setAsking(null), onDone: () => setSaved(true) },
  );
  const used = guard.used_by.length > 0;
  const back = path("guards");
  const send = () => save.mutate({ labels, definition });
  return (
    <>
      <Frame
        title={named(guard.labels)}
        back={back}
        from={texts.title}
        note={
          <>
            <GuardLockNote />
            {guard.problem && (
              <p className="banner alert">{textOf(guard.problem) ?? t.common.unexpected}</p>
            )}
          </>
        }
        known={known}
        object={guard.object}
        other={guard.other}
        definition={definition}
        seen={changed ? null : guard.key}
        onSubmit={() => {
          setSaved(false);
          // Everything that uses it follows at once.
          if (used && changed) setAsking("save");
          else send();
        }}
        actions={
          locked ? null : (
            <>
              <Button type="submit" primary busy={save.isPending}>
                {t.common.save}
              </Button>
              <Link className="button secondary" to={back}>
                {t.common.cancel}
              </Link>
              <Button idle={used} onClick={() => setAsking("delete")}>
                {t.common.delete}
              </Button>
              {used && <span className="muted">{texts.cannotDelete}</span>}
              {saved && !changed && <output className="muted">{texts.saved}</output>}
            </>
          )
        }
        error={save.error}
        usedBy={<UsedBy uses={guard.used_by} />}
      >
        <NameInputs
          value={labels}
          onChange={setLabels}
          error={save.error}
          {...(locked && { readOnly: true })}
        />
        <p className="muted">{t.objects.key + t.common.colon + guard.key}</p>
        <Group
          known={known}
          object={guard.object}
          other={guard.other}
          draft={draft}
          onChange={setDraft}
          path="definition"
          readOnly={locked}
          error={save.error}
        />
      </Frame>
      {asking === "save" && (
        <Dialog title={texts.changeUsed} onClose={() => setAsking(null)}>
          <p>{texts.changeUsedHelp}</p>
          <Uses uses={guard.used_by} />
          <ErrorNote error={save.error} />
          <div className="row">
            <Button onClick={() => setAsking(null)}>{t.common.cancel}</Button>
            <Button primary busy={save.isPending} onClick={send}>
              {t.common.save}
            </Button>
          </div>
        </Dialog>
      )}
      {asking === "delete" && (
        <Deletion
          guard={guard}
          onClose={() => setAsking(null)}
          onDeleted={unsaved.release}
          onDone={() => unsaved.leave(back, { replace: true })}
        />
      )}
      {unsaved.dialog}
    </>
  );
}

function Deletion({
  guard,
  onClose,
  onDeleted,
  onDone,
}: {
  guard: GuardDetail;
  onClose: () => void;
  onDeleted: () => void;
  onDone: () => void;
}) {
  const { api } = useTenant();
  const remove = useGuardChange(() => api<void>("DELETE", `/guards/${guard.id}`), {
    onSaved: onDeleted,
    onDone,
  });
  return (
    <Dialog title={t.common.deleting(named(guard.labels))} onClose={onClose}>
      <p>{t.common.noWayBack}</p>
      <ErrorNote error={remove.error} />
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button primary busy={remove.isPending} onClick={() => remove.mutate()}>
          {t.guards.delete}
        </Button>
      </div>
    </Dialog>
  );
}

function UsedBy({ uses }: { uses: Usage[] }) {
  const texts = t.guards;
  return (
    <section className="card stack tight">
      <h2>{texts.usedBy}</h2>
      {uses.length === 0 ? <p className="muted">{texts.uses(0)}</p> : <Uses uses={uses} />}
    </section>
  );
}

/** Each one leads to its own page. */
function Uses({ uses }: { uses: Usage[] }) {
  const modules = useContext(Modules);
  const { path } = useTenant();
  return (
    <ul className="stack tight">
      {uses.map(({ object, id, labels }) => {
        const look = modules.map(({ objects }) => objects?.[object]).find(Boolean);
        const to = look?.path?.(id);
        return (
          <li key={object + id}>
            {to ? <Link to={path(to)}>{named(labels)}</Link> : named(labels)}
          </li>
        );
      })}
    </ul>
  );
}

/** The last value, once it no longer changes. */
function useSettled<T>(value: T): T {
  const [settled, setSettled] = useState(value);
  useEffect(() => {
    const timer = setTimeout(() => setSettled(value), 400);
    return () => clearTimeout(timer);
  }, [value]);
  return settled;
}

/** What making a guard and changing one have in common. */
function Frame({
  title,
  back,
  from,
  note,
  known,
  object,
  other,
  definition,
  seen,
  onSubmit,
  actions,
  error,
  usedBy,
  children,
}: {
  title: string;
  back: string;
  /** Name of the page that `back` leads to. */
  from: string;
  note: ReactNode;
  known: Known;
  object: string;
  other: string | null;
  definition: GuardGroup;
  /** Key of the guard, if it is saved as it is shown. */
  seen: string | null;
  onSubmit: () => void;
  actions: ReactNode;
  error: unknown;
  usedBy?: ReactNode;
  children: ReactNode;
}) {
  const { tenant, can } = useTenant();
  const text = useSettled(JSON.stringify(definition));
  const asked = useMemo(() => JSON.parse(text) as GuardGroup, [text]);
  // Without the other record, nothing can be tried.
  const ready = isComplete(asked) && other === null && can(typeOf(known, object)!.read);
  const field = error instanceof ApiError ? (error.field ?? "") : "";
  const told = field.startsWith("definition") || field === "labels.en" || isAboutNames(error, tenant);
  return (
    <div className="stack">
      <BackLink to={back}>{from}</BackLink>
      {note}
      <h1>{title}</h1>
      <form
        className="card stack guard-form"
        noValidate
        onSubmit={(event) => {
          event.preventDefault();
          onSubmit();
        }}
      >
        {children}
        {other !== null ? (
          <p className="muted">{t.guards.noTrialWithOther}</p>
        ) : ready ? (
          <Met known={known} object={object} definition={asked} seen={seen} />
        ) : (
          <p className="muted">{t.guards.incomplete}</p>
        )}
        <p className="muted">{t.guards.whatCounts}</p>
        {!told && <ErrorNote error={error} />}
        {actions && <div className="row">{actions}</div>}
      </form>
      {ready && <Trial key={object} known={known} object={object} definition={asked} />}
      {usedBy}
    </div>
  );
}

function Met({
  known,
  object,
  definition,
  seen,
}: {
  known: Known;
  object: string;
  definition: GuardGroup;
  seen: string | null;
}) {
  const { path } = useTenant();
  const count = useCount({ object, definition });
  const list = useContext(Modules)
    .map(({ objects }) => objects?.[object]?.list)
    .find(Boolean);
  if (count.error) return <ErrorNote error={count.error} />;
  if (!count.data) return <Loading />;
  const { met, total } = count.data;
  const type = typeOf(known, object)!;
  return (
    <output className={count.isPlaceholderData ? "stale" : undefined}>
      <strong>{t.guards.count(met, total, named(type.many).toLocaleLowerCase())}</strong>{" "}
      {seen && list && met > 0 && (
        <Link to={path(`${list}?guard=${encodeURIComponent(seen)}`)}>{t.guards.seeThem}</Link>
      )}
    </output>
  );
}
