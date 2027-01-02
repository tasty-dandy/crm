/** An event that the company makes: its names, its module, and its fields. */
import { type ReactNode, useCallback, useMemo, useRef, useState } from "react";
import {
  Link,
  Navigate,
  useLocation,
  useNavigate,
  useParams,
  useSearchParams,
} from "react-router";
import type { Action } from "../../api/types/Action.ts";
import type { BusinessEvent } from "../../api/types/BusinessEvent.ts";
import type { BusinessEventInput } from "../../api/types/BusinessEventInput.ts";
import type { BusinessEventUpdate } from "../../api/types/BusinessEventUpdate.ts";
import type { DateRule } from "../../api/types/DateRule.ts";
import type { DateDeed } from "../../api/types/DateDeed.ts";
import type { EventDeed } from "../../api/types/EventDeed.ts";
import type { GuardDetail } from "../../api/types/GuardDetail.ts";
import type { Labels } from "../../api/types/Labels.ts";
import type { Names } from "../../api/types/Names.ts";
import type { OwnModule } from "../../api/types/OwnModule.ts";
import type { Structure } from "../../api/types/Structure.ts";
import type { StructureTable } from "../../api/types/StructureTable.ts";
import type { ValueList } from "../../api/types/ValueList.ts";
import { languagesOf } from "../../core/languages.ts";
import { useRoles } from "../../core/queries.ts";
import { useOrigin } from "../../core/origin.ts";
import { useTenant } from "../../core/tenant.ts";
import { UnknownPage } from "../../core/TenantShell.tsx";
import { culture, t } from "../../i18n/index.ts";
import { named, ownName } from "../../i18n/names.ts";
import type { Property, Value } from "../../property-grid/index.ts";
import {
  BackLink,
  Button,
  LinkButton,
  LoadFailure,
  Loading,
  SaveButton,
  usePageTitle,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { useTyped } from "../../ui/typing.ts";
import { objectKeyFor } from "../schemas/keys.ts";
import { AddedFieldGrid, NewFieldGrid } from "../schemas/objects/FieldGrid.tsx";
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
import { useModuleLock } from "../schemas/objects/ModuleGrid.tsx";
import { addedType, objectsOf, type Scope } from "../schemas/objects/model.ts";
import { keyOf, namesToSend } from "../schemas/objects/naming.ts";
import { pathTo, type Place, placeOf } from "../schemas/objects/place.ts";
import { useStructure } from "../schemas/objects/queries.ts";
import { type Arrival, CurrentObject, useDeleting } from "../schemas/objects/scope.ts";
import { useLists, useOwnModules, useSchemaChange, useSchemas } from "../schemas/queries.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { activeOnly } from "../schemas/values.ts";
import { MODULE } from "../widgets/roundTrip.ts";
import { lastModule } from "../schemas/objects/lastModule.ts";
import { roleProperties, roleValues, rolesWith } from "../buttons/rights.ts";
import { ModuleSide } from "../schemas/objects/ModuleSide.tsx";
import { useGuards } from "../guards/queries.ts";
import { useWorkflows } from "../workflows/queries.ts";
import { type EventTrip, eventTripOf, fullKey, type MadeEvent } from "./roundTrip.ts";
import { eventPath, EVENTS, eventsPath, NEW_DATE, withoutDate } from "./address.ts";
import { Around, DatePanel, useDateRules } from "./DateRules.tsx";
import { DeparturesOf } from "./Departures.tsx";
import { EVENTS_API, useApplicationEvents, useDateActions, useEventActions } from "./queries.ts";
import "../widgets/build/build.css";

interface Data {
  events: BusinessEvent[];
  modules: OwnModule[];
  structure: Structure;
  schemas: ExtendedSchema[];
  lists: ValueList[];
  actions: Action<EventDeed>[];
}

function useData(): { data: Data; waiting: null } | { data: null; waiting: ReactNode } {
  const [events, modules, structure, schemas, lists, actions] = [
    useApplicationEvents(),
    useOwnModules(),
    useStructure(),
    useSchemas(),
    useLists(),
    useEventActions(),
  ];
  if (
    events.data &&
    modules.data &&
    structure.data &&
    schemas.data &&
    lists.data &&
    actions.data
  ) {
    return {
      data: {
        events: events.data.own,
        modules: modules.data,
        structure: structure.data,
        schemas: schemas.data,
        lists: lists.data,
        actions: actions.data,
      },
      waiting: null,
    };
  }
  const failed = [events, modules, structure, schemas, lists, actions].find(({ error }) => error);
  return {
    data: null,
    waiting: failed ? (
      <LoadFailure error={failed.error} retry={() => void failed.refetch()} />
    ) : (
      <Loading />
    ),
  };
}

export function NewEvent() {
  const [params] = useSearchParams();
  const { data, waiting } = useData();
  if (!data) return waiting;
  return <Making {...data} first={params.get(MODULE) ?? ""} trip={eventTripOf(params)} />;
}

const keyProperty = (help?: string): Property => ({
  key: "key",
  label: t.objects.key,
  group: "general",
  type: "text",
  readOnly: true,
  code: true,
  ...(help && { help }),
});

function Making({
  modules,
  structure,
  actions,
  first,
  trip,
}: Data & { first: string; trip: EventTrip | null }) {
  const [own] = languagesOf(useTenant().tenant);
  const { tenant, perform, path } = useTenant();
  const adding = actions.find(({ key }) => key === "add")!;
  const { pathname } = useLocation();
  const lock = useModuleLock();
  const readOnly = lock !== null;
  const origin = useOrigin();
  usePageTitle(t.events.create);
  const only = modules.length === 1 ? modules[0]!.key : "";
  const empty = {
    labels: (trip?.name ? { [own]: trip.name } : {}) as Labels,
    module: modules.some(({ key }) => key === first) ? first : only,
    workflow: trip?.workflow || null,
  };
  const [typed, setTyped] = useState<typeof empty | null>(null);
  const draft = typed ?? empty;
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(typed !== null, toSave);
  // Without another in place of one that is taken: the server says which module has it.
  const ownKey = keyOf(draft.labels, [], objectKeyFor);
  const key = fullKey(draft.module, draft.workflow, ownKey);
  const workflows = useWorkflows();
  const itsWorkflows = (workflows.data ?? []).filter(({ module }) => module === draft.module);
  const add = useSchemaChange(
    () => {
      const input: BusinessEventInput = {
        module: draft.module,
        ...(draft.workflow && { workflow: draft.workflow }),
        key: ownKey,
        labels: namesToSend(tenant, draft.labels, LABELS),
      };
      return perform<BusinessEvent>(adding, "POST", EVENTS_API, input);
    },
    ({ id, key }) => {
      leaving.release();
      if (trip) {
        const state: MadeEvent = { event: `event.${key}` };
        return leaving.leave(path(trip.back), { state });
      }
      const state: Arrival = { notice: t.events.created };
      leaving.leave(path(eventPath(id)), { replace: true, state });
    },
  );
  const properties: Property[] = [
    ...newNameProperties(tenant, readOnly, t.events.example),
    keyProperty(t.events.keyHelp),
    {
      key: "module",
      label: t.objects.module,
      group: "general",
      type: "choice",
      required: true,
      // The workflow that asked for it is in this one.
      readOnly: readOnly || trip !== null,
      choices: modules
        .map((module) => ({ value: module.key, label: named(module.labels) }))
        .toSorted((a, b) => a.label.localeCompare(b.label, culture)),
      help: t.events.moduleHelp,
    },
    {
      key: "workflow",
      label: t.events.workflow,
      group: "general",
      type: "choice",
      readOnly,
      none: t.events.noWorkflow,
      choices: itsWorkflows
        .map((one) => ({ value: one.key, label: named(one.labels) }))
        .toSorted((a, b) => a.label.localeCompare(b.label, culture)),
      help: t.events.workflowHelp,
    },
  ];
  const page = (
    <div className="building stack">
      {trip ? (
        <BackLink to={path(trip.back)}>{trip.from}</BackLink>
      ) : (
        <BackLink to={path(eventsPath)}>{t.events.title}</BackLink>
      )}
      <div className="card">
        {modules.length === 0 ? (
          <p>{t.events.noModule}</p>
        ) : (
          <Grid
            form={toSave}
            subject="new"
            making
            kind={t.events.event}
            title={t.events.create}
            lock={lock?.why}
            groups={[
              { key: "general", label: t.objects.general },
              ...newTranslations(tenant),
            ]}
            properties={properties}
            values={{ ...nameValues(draft.labels), key: key || null, module: draft.module || null, workflow: draft.workflow }}
            errors={errorsOf(add.error, properties)}
            onChange={(property, value) => {
              const labels = renamed(draft.labels, property, value);
              if (labels) setTyped({ ...draft, labels });
              else if (property === "module") {
                // Its workflows are not those of another module.
                setTyped({ ...draft, module: String(value ?? ""), workflow: null });
              } else if (property === "workflow") {
                setTyped({ ...draft, workflow: value ? String(value) : null });
              }
              if (add.error) add.reset();
            }}
            {...(!readOnly && { onSubmit: () => !add.isPending && add.mutate(undefined) })}
            footer={
              lock ? (
                lock.action
              ) : (
                <>
                  <OtherError error={add.error} properties={properties} />
                  <Button type="submit" primary busy={add.isPending}>
                    {trip ? t.guards.createAndReturn : ownName(adding.names)}
                  </Button>
                  <LinkButton to={path(trip?.back ?? origin ?? eventsPath)}>{t.common.cancel}</LinkButton>
                </>
              )
            }
          />
        )}
      </div>
      {leaving.dialog}
    </div>
  );
  const module =
    modules.find((one) => one.key === first)?.key ?? lastModule(tenant.id, { structure, modules });
  return (
    <Layout
      path={pathname}
      side={<ModuleSide structure={structure} modules={modules} module={module} />}
    >
      {page}
    </Layout>
  );
}

/** An event, and one of its fields beside if the address names it. */
export function EditEvent() {
  const { data, waiting } = useData();
  const rules = useDateRules();
  const guards = useGuards();
  const dates = useDateActions();
  const { "*": address = "" } = useParams();
  const { rest, date } = withoutDate(address);
  const { path } = useTenant();
  const { state } = useLocation();
  if (!data) return waiting;
  const place = placeOf(rest, "");
  if (!place) return <UnknownPage />;
  const event = "table" in place && data.events.find(({ id }) => id === place.table);
  if (!event) {
    // A list and a norm belong to no event: any object can show them.
    const elsewhere =
      place.kind === "norm" ||
      place.kind === "newNorm" ||
      ("table" in place && data.lists.some(({ key }) => key === place.table));
    const home = objectsOf(data.structure)[0];
    if (elsewhere && home) {
      return <Navigate to={path(pathTo(home.object, place))} state={state} replace />;
    }
    return <UnknownPage />;
  }
  if (!rules.data || !guards.data || !dates.data) {
    const failed = [rules, guards, dates].find(({ error }) => error);
    return failed ? (
      <LoadFailure error={failed.error} retry={() => void failed.refetch()} />
    ) : (
      <Loading />
    );
  }
  const its = rules.data.filter((rule) => rule.event === event.key);
  return (
    <Editing
      {...data}
      key={event.id}
      event={event}
      place={place}
      date={date}
      rules={its}
      guards={guards.data}
      dateActions={dates.data}
    />
  );
}

/** Whatever the language: the names of an event are those that the company gave. */
const namesOf = (labels: Labels): Names => {
  const name = named(labels);
  return { fr: name, en: name, es: name, de: name, it: name };
};

function Editing({
  modules,
  structure,
  schemas,
  lists,
  event,
  place,
  date,
  rules,
  guards,
  actions,
  dateActions,
}: Data & {
  event: BusinessEvent;
  place: Place;
  /** The id of the one that is open beside, if one is. */
  date: string | null;
  rules: DateRule[];
  guards: GuardDetail[];
  dateActions: Action<DateDeed>[];
}) {
  const { path } = useTenant();
  const navigate = useNavigate();
  const { state, pathname } = useLocation();
  const lock = useModuleLock();
  usePageTitle(named(event.labels));
  const schema = schemas.find(({ id }) => id === event.schema_id);
  // For the grids of the fields: an event has them as a table does.
  const table = useMemo<StructureTable>(() => {
    const names = namesOf(event.labels);
    return {
      key: event.id,
      kind: "object",
      block: event.module,
      object: EVENTS,
      names,
      one: names,
      read: "",
      target: schema?.target ?? null,
      values: null,
      fields: [],
    };
  }, [event, schema]);
  const scope = useMemo<Scope>(
    () => ({
      structure,
      schemas,
      ownLists: lists.filter(({ own }) => own),
      main: table,
      tables: [table],
      links: [],
      relations: [],
    }),
    [structure, schemas, lists, table],
  );
  const open = useCallback(
    (to: Place) => void navigate(path(pathTo(EVENTS, to))),
    // oxlint-disable-next-line react/exhaustive-deps -- the paths of a tenant do not change
    [navigate],
  );
  const context = useMemo(
    () => ({
      scope,
      open,
      pick: () => {},
      arrival: (state ?? {}) as Arrival,
      event: { lock: lock?.why ?? null },
    }),
    // oxlint-disable-next-line react/exhaustive-deps -- drawn again with the page
    [scope, open, state, lock?.why],
  );
  const fields = activeOnly(schema?.fields ?? []);
  const field = place.kind === "field" && fields.find(({ id }) => id === place.field);
  const module = modules.find(({ key }) => key === event.module);
  if (!module || !schema || (place.kind === "field" && !field)) return <UnknownPage />;
  const adding = place.kind === "newField";
  if (!field && !adding && place.kind !== "table") return <UnknownPage />;
  const rule = rules.find(({ id }) => id === date);
  if (date && ((date !== NEW_DATE && !rule) || place.kind !== "table")) return <UnknownPage />;
  const beside = date ? (
    <DatePanel
      key={date}
      event={event}
      rule={rule ?? null}
      schema={schema}
      guards={guards}
      actions={dateActions}
    />
  ) : field ? (
    <AddedFieldGrid key={field.id} table={table} field={field} used={false} />
  ) : adding ? (
    <NewFieldGrid table={table} group={undefined} />
  ) : null;
  return (
    <CurrentObject value={context}>
      <Layout
        side={<ModuleSide structure={structure} modules={modules} module={module.key} />}
        path={pathname}
        {...(beside && { grid: () => beside })}
      >
        <div className="building stack">
          <BackLink to={path(eventsPath)}>{t.events.title}</BackLink>
          <div className="card">
            {/* Going to a field or to a date leaves it, as any other page. */}
            <Settings
              key={pathname}
              event={event}
              module={module}
              actions={actions}
              notice={!beside}
            />
          </div>
          <section className="card stack" aria-label={t.events.itsFields}>
            <h2>{t.events.itsFields}</h2>
            {fields.length === 0 && <p className="muted">{t.events.noField}</p>}
            <ul className="stack tight">
              {fields.map((one) => (
                <li key={one.id}>
                  <Link
                    className="link"
                    to={path(pathTo(EVENTS, { kind: "field", table: event.id, field: one.id }))}
                    aria-current={field && field.id === one.id ? "true" : undefined}
                  >
                    {named(one.labels)}
                  </Link>{" "}
                  <span className="muted">
                    {t.events.fieldKind(addedType(scope, one), one.required)}
                  </span>
                </li>
              ))}
            </ul>
            {!lock && (
              <div className="row">
                <LinkButton
                  to={path(pathTo(EVENTS, { kind: "newField", table: event.id, group: null }))}
                >
                  ＋ {t.objects.addField}
                </LinkButton>
              </div>
            )}
          </section>
          <Around event={event} rules={rules} open={date} actions={dateActions} />
          {rule && <DeparturesOf key={rule.id} rule={rule} guards={guards} />}
        </div>
      </Layout>
    </CurrentObject>
  );
}

/** What can be changed of an event. */
interface Typed {
  labels: Labels;
  /** Ids of those that can send it. */
  roles: string[];
}

function Settings({
  event,
  module,
  actions,
  notice,
}: {
  event: BusinessEvent;
  module: OwnModule;
  actions: Action<EventDeed>[];
  /** Whether what was just done is about the event, and not about a field. */
  notice: boolean;
}) {
  const { tenant, perform, path } = useTenant();
  const of = (key: EventDeed) => actions.find((one) => one.key === key)!;
  const [changing, deletion] = [of("change"), of("delete")];
  const { state } = useLocation();
  const lock = useModuleLock();
  const readOnly = lock !== null;
  const { typed, draft, setTyped, sends, keeps } = useTyped<Typed>({
    labels: event.labels,
    roles: event.roles,
  });
  const roles = useRoles();
  const [done, setDone] = useState(notice ? ((state as Arrival | null)?.notice ?? null) : null);
  const [deleting, setDeleting] = useDeleting();
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(typed !== null, toSave);
  const url = `${EVENTS_API}/${event.id}`;
  const save = useSchemaChange(
    (input: BusinessEventUpdate) => {
      sends({ labels: input.labels, roles: input.roles ?? event.roles });
      return perform(changing, "PUT", url, input);
    },
    () => {
      setDone(keeps() ? t.events.saved : null);
    },
  );
  const remove = useSchemaChange(async () => {
    await perform(deletion, "DELETE", url);
    // Before the events are read again: this one is not there any more.
    leaving.release();
    leaving.leave(path(eventsPath), { replace: true });
  });
  const who = roleProperties(roles.data ?? [], draft.roles, "who", readOnly);
  const properties: Property[] = [
    ...nameProperties(tenant, readOnly),
    keyProperty(),
    { key: "module", label: t.objects.module, group: "general", type: "text", readOnly: true },
    ...who,
  ];
  const onChange = (property: string, value: Value) => {
    const labels = renamed(draft.labels, property, value);
    const given = rolesWith(draft.roles, property, value);
    if (!labels && !given) return;
    setTyped({ labels: labels ?? draft.labels, roles: given ? given.toSorted() : draft.roles });
    setDone(null);
    if (save.error) save.reset();
  };
  return (
    <>
      <Grid
        form={toSave}
        subject={event.id}
        kind={t.events.event}
        title={named(event.labels)}
        lock={lock?.why}
        done={done}
        groups={[
          { key: "general", label: t.objects.general },
          { key: "who", label: t.events.who, help: t.events.whoHelp },
          ...translations(tenant),
        ]}
        properties={properties}
        values={{
          ...nameValues(draft.labels),
          key: event.key,
          module: named(module.labels),
          ...roleValues(who, draft.roles),
        }}
        errors={errorsOf(save.error, properties)}
        onChange={onChange}
        {...(!readOnly && { onSubmit: () => !save.isPending && save.mutate(draft) })}
        footer={
          lock ? (
            lock.action
          ) : (
            <>
              <OtherError error={save.error ?? roles.error} properties={properties} />
              <SaveButton changed={typed !== null} busy={save.isPending} />
              <Button danger onClick={() => setDeleting(true)}>{t.common.delete}</Button>
            </>
          )
        }
      />
      {deleting && (
        <Deletion
          name={named(event.labels)}
          what={ownName(deletion.names)}
          error={remove.error}
          busy={remove.isPending}
          onConfirm={() => remove.mutate(undefined)}
          onClose={() => {
            setDeleting(false);
            remove.reset();
          }}
        >
          {t.events.deleteHelp}
        </Deletion>
      )}
      {leaving.dialog}
    </>
  );
}
