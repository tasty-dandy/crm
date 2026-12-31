/** Setting a workflow in « Modules »: what starts it, its steps, and what leads from one to another. */
import { type ReactNode, useEffect, useRef, useState } from "react";
import { Navigate, useLocation, useParams, useSearchParams } from "react-router";
import type { Labels } from "../../api/types/Labels.ts";
import type { OwnModule } from "../../api/types/OwnModule.ts";
import type { ServiceOffer } from "../../api/types/ServiceOffer.ts";
import type { Workflow } from "../../api/types/Workflow.ts";
import type { WorkflowDetail } from "../../api/types/WorkflowDetail.ts";
import type { WorkflowEvent } from "../../api/types/WorkflowEvent.ts";
import type { WorkflowInput } from "../../api/types/WorkflowInput.ts";
import type { WorkflowMoment } from "../../api/types/WorkflowMoment.ts";
import type { WorkflowUpdate } from "../../api/types/WorkflowUpdate.ts";
import { ApiError } from "../../api/error.ts";
import { languagesOf } from "../../core/languages.ts";
import { ORIGIN } from "../../core/addresses.ts";
import { useOrigin } from "../../core/origin.ts";
import { addressWith, forget, keep, kept, RESUMED } from "../../core/stash.ts";
import { useTenant } from "../../core/tenant.ts";
import { UnknownPage } from "../../core/TenantShell.tsx";
import { t } from "../../i18n/index.ts";
import { messageOf } from "../../i18n/messages.ts";
import { named, ownName } from "../../i18n/names.ts";
import type { Property, Value } from "../../property-grid/index.ts";
import {
  Button,
  Dialog,
  LinkButton,
  LoadFailure,
  Loading,
  SaveButton,
  usePageTitle,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { ButtonRules } from "../buttons/ButtonRules.tsx";
import { insertablesOn } from "../buttons/sources.ts";
import type { Known as Values } from "../guards/definition.ts";
import { useKnown } from "../guards/queries.ts";
import type { Returned } from "../guards/roundTrip.ts";
import type { Choice } from "../records/Picker.tsx";
import { objectKeyFor } from "../schemas/keys.ts";
import { Deletion, Grid, LABELS, nameValues, renamed, translations } from "../schemas/objects/Grid.tsx";
import { Layout } from "../schemas/objects/Layout.tsx";
import { objectsOf } from "../schemas/objects/model.ts";
import { useModuleLock } from "../schemas/objects/ModuleGrid.tsx";
import { keyOf } from "../schemas/objects/naming.ts";
import { reachOf } from "../schemas/objects/needs.ts";
import { pathToModule } from "../schemas/objects/place.ts";
import type { Arrival } from "../schemas/objects/scope.ts";
import { offersOf } from "../services/offers.ts";
import { useOffers } from "../services/queries.ts";
import { sorted } from "../widgets/arrange/editor.ts";
import { Others } from "../widgets/arrange/grids.tsx";
import { type Building, useBuilding } from "../widgets/arrange/queries.ts";
import { MODULE } from "../widgets/roundTrip.ts";
import { workflowPath, WORKFLOWS_PATH } from "./address.ts";
import { actionText, called, CREATE, objectText, placesAt, SEND, START } from "./actions.ts";
import { useAutomations } from "./automations/queries.ts";
import { startablesOf } from "./automations/starting.ts";
import { ActionFields } from "./ActionFields.tsx";
import { Diagram } from "./Diagram.tsx";
import {
  changedAction,
  changedActions,
  changedStep,
  changedWay,
  definitionOf,
  type DraftAction,
  draftOf,
  movedAction,
  newAction,
  newStart,
  newStep,
  newWay,
  type Subject,
  subjectOf,
  type WorkflowDraft,
  withoutStep,
  withStep,
} from "./draft.ts";
import { actionPart, guardOfWay, type Part, stepPart, textProperties, type WayGuard, wayPart } from "./grids.tsx";
import { ModuleSide } from "../schemas/objects/ModuleSide.tsx";
import {
  addressOf,
  useRelations,
  useWorkflowChange,
  useWorkflowEvents,
  useWorkflows,
  WORKFLOWS,
} from "./queries.ts";
import { sendablesOf } from "./sending.ts";
import { SentEvent } from "./SentEvent.tsx";
import { guardSubjects } from "./origins.ts";
import { Starts } from "./Starts.tsx";
import { Versions } from "./Versions.tsx";
import { type Known, recordsText } from "./words.ts";
import "../widgets/build/build.css";
import "./workflows.css";

export function NewWorkflow() {
  const [params] = useSearchParams();
  return (
    <Frame>
      {(loaded) => {
        const module = loaded.data.modules.find(({ key }) => key === params.get(MODULE));
        if (!module) return <UnknownPage />;
        return <Editing key={module.key} {...loaded} module={module} workflow={null} />;
      }}
    </Frame>
  );
}

export function EditWorkflow() {
  const { id = "" } = useParams();
  const { path } = useTenant();
  const [round, setRound] = useState(0);
  return (
    <Frame>
      {({ again, ...loaded }) => {
        const workflow = loaded.workflows.find((one) => one.id === id);
        // Someone may have deleted it.
        if (!workflow) return <Navigate to={path("objets")} replace />;
        const module = loaded.data.modules.find(({ key }) => key === workflow.module);
        if (!module) return <UnknownPage />;
        return (
          <Editing
            key={`${id} ${round}`}
            {...loaded}
            module={module}
            workflow={workflow}
            again={async () => {
              await again();
              setRound(round + 1);
            }}
          />
        );
      }}
    </Frame>
  );
}

interface Loaded {
  data: Building;
  workflows: WorkflowDetail[];
  events: WorkflowEvent[];
  values: Values;
  again: () => Promise<unknown>;
}

function Frame({ children }: { children: (loaded: Loaded) => ReactNode }) {
  const [building, workflows, events] = [useBuilding(), useWorkflows(), useWorkflowEvents()];
  const values = useKnown();
  const again = () =>
    Promise.all([building.refetch(), workflows.refetch(), events.refetch(), values.refetch()]);
  // Someone may have changed a workflow since they were last read.
  if (!building.data || !workflows.data || !workflows.isFetchedAfterMount || !events.data || !values.data) {
    const error = building.error ?? workflows.error ?? events.error ?? values.error;
    return error ? <LoadFailure error={error} retry={() => void again()} /> : <Loading />;
  }
  return children({
    data: building.data,
    workflows: workflows.data,
    events: events.data,
    values: values.data,
    again,
  });
}

/** Where the guard being made goes. */
type GuardPlace =
  | { start: number }
  | { step: number; way: number; which: WayGuard }
  | { step: number; moment: WorkflowMoment; action: number }
  /** A case of the text of a field. */
  | { step: number; moment: WorkflowMoment; action: number; field: string; rank: number };

/** What is kept while someone makes a guard. */
interface Kept {
  first: WorkflowDraft;
  draft: WorkflowDraft;
  version: number;
  object: string;
  key: string | null;
  subject: Subject;
  target: GuardPlace;
}

const stashOf = (id: string | null) => `workflow.${id ?? "new"}`;

function withGuard(draft: WorkflowDraft, target: GuardPlace, guard: string): WorkflowDraft {
  if ("start" in target) {
    const starts = draft.starts.map((one) => (one.id === target.start ? { ...one, guard } : one));
    return { ...draft, starts };
  }
  const step = draft.steps.find(({ id }) => id === target.step);
  if (!step) return draft;
  if ("way" in target) {
    const way = step.ways.find(({ id }) => id === target.way);
    return way ? changedWay(draft, step, way.id, guardOfWay(way, target.which, guard)) : draft;
  }
  const { moment, action: id } = target;
  if (!("field" in target)) return changedAction(draft, step, moment, id, { guard });
  const values = step.actions[moment].find((action) => action.id === id)?.values;
  const fill = values?.[target.field];
  if (fill?.mode !== "cases") return draft;
  const cases = fill.cases.map((one, rank) => (rank === target.rank ? { ...one, guard } : one));
  return changedAction(draft, step, moment, id, {
    values: { ...values, [target.field]: { ...fill, cases } },
  });
}

/** Nothing but a first step, that is named with the workflow. */
const EMPTY: WorkflowDraft = {
  labels: {},
  multiple: false,
  starts: [newStart([])],
  steps: [newStep([])],
};

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

function Editing({
  data,
  events: allEvents,
  values,
  module,
  workflow,
  again,
}: Omit<Loaded, "workflows"> & {
  module: OwnModule;
  /** `null` for a new one. Read again when records advance. */
  workflow: WorkflowDetail | null;
}) {
  const texts = t.workflows;
  const { tenant, path, can } = useTenant();
  const { state, pathname } = useLocation();
  const [params] = useSearchParams();
  const origin = useOrigin();
  const lock = useModuleLock();
  const readOnly = lock !== null;
  const objects = objectsOf(data.structure);
  // The server checks the same.
  const reach = reachOf(data.modules, module.key);
  const possible = objects.filter(({ block }) => reach.includes(block));

  const [resumed] = useState(() =>
    params.has(RESUMED) ? kept<Kept>(tenant.id, stashOf(workflow?.id ?? null)) : null,
  );
  const [first, setFirst] = useState(
    () => resumed?.first ?? (workflow ? draftOf(workflow) : EMPTY),
  );
  const [draft, setDraft] = useState(() => {
    if (!resumed) return first;
    const guard = (state as Returned | null)?.guard;
    return guard ? withGuard(resumed.draft, resumed.target, guard) : resumed.draft;
  });
  const [version, setVersion] = useState(resumed?.version ?? workflow?.version ?? 0);
  const [object, setObject] = useState(
    resumed?.object ?? workflow?.object ?? 
      (possible.find(({ block }) => block === module.key) ?? possible[0])?.object ??
      "",
  );
  /** `null` as long as nobody typed one: it comes from the name in English, if there is one. */
  const [typedKey, setTypedKey] = useState(resumed?.key ?? null);
  const [subject, setSubject] = useState<Subject>(
    resumed?.subject ??
      (workflow ? { type: "step", step: first.steps[0]!.id } : { type: "workflow" }),
  );
  /** The record that texts are tried on. */
  const [example, setExample] = useState<Choice | null>(null);
  const [question, setQuestion] = useState<"conflict" | "delete" | null>(null);
  const [done, setDone] = useState((state as Arrival | null)?.notice ?? null);
  const changed = !same(draft, first) || typedKey !== null;
  const toSave = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(changed, toSave);
  const key = workflow?.key ?? typedKey ?? keyOf(draft.labels, [], objectKeyFor);
  const name = named(draft.labels) || texts.create;
  usePageTitle(name);

  // This one is only taken back once.
  useEffect(() => {
    if (!resumed) return;
    const query = new URLSearchParams(location.search);
    query.delete(RESUMED);
    history.replaceState({ ...history.state, usr: null }, "", addressWith(location.pathname, query));
    forget(tenant.id, stashOf(workflow?.id ?? null));
  }, [resumed, tenant.id, workflow?.id]);

  const table = objects.find((one) => one.object === object);
  const known: Known = { events: allEvents, guards: data.guards, values, objects: data.objects };
  const events = allEvents.filter(
    ({ about, of, module: by }) =>
      by !== null
        ? // Those of the company are sent from any record.
          reach.includes(by)
        : about.includes(object) &&
          reach.includes(objects.find((one) => one.object === of)?.block ?? ""),
  );
  const nameOf = (id: number | null) => {
    const step = draft.steps.find((one) => one.id === id);
    return step ? named(step.labels) || texts.unnamed : texts.toChoose;
  };

  const save = useWorkflowChange<void, Workflow>(
    (api) => {
      const { labels } = draft;
      const definition = definitionOf(draft);
      if (workflow) {
        const update: WorkflowUpdate = { version, labels, definition };
        return api("PUT", addressOf(workflow), update);
      }
      const input: WorkflowInput = { key, labels, object, definition };
      return api("POST", `${WORKFLOWS}/${module.key}`, input);
    },
    {
      onSaved: () => {
        if (!workflow) unsaved.release();
      },
      onDone: (saved) => {
        if (!workflow) {
          const arrival: Arrival = { notice: texts.created };
          return unsaved.leave(path(workflowPath(saved.id)), { replace: true, state: arrival });
        }
        const next = draftOf(saved);
        // Those that were just made have other numbers now.
        setSubject(movedTo(subject, draft, next));
        setFirst(next);
        setDraft(next);
        setVersion(saved.version);
        setDone(texts.saved);
      },
    },
  );
  const remove = useWorkflowChange<void>((api) => api("DELETE", addressOf(workflow!)), {
    onSaved: unsaved.release,
    onDone: () => unsaved.leave(path(pathToModule(module.key)), { replace: true }),
  });
  const send = () => {
    if (save.isPending) return;
    save.mutate(undefined, {
      onError: (error) => {
        const { reason, field } = error instanceof ApiError ? error : {};
        if (reason?.reason === "workflow_changed") setQuestion("conflict");
        // Shows where it is.
        else if (workflow && field) setSubject(subjectOf(field, draft));
      },
    });
  };
  const change = (next: WorkflowDraft) => {
    setDraft(next);
    setDone(null);
    if (save.error) save.reset();
  };

  const refusal = question === null && save.error instanceof ApiError ? save.error : null;
  const unreachable = refusal?.reason?.reason === "step_out_of_reach";
  const problem = (field: string) => (refusal?.field === field ? messageOf(refusal) : null);

  const query = new URLSearchParams(
    workflow ? {} : { [MODULE]: module.key, ...(origin && { [ORIGIN]: origin }) },
  );
  query.set(RESUMED, "1");
  const back = addressWith(workflow ? workflowPath(workflow.id) : `${WORKFLOWS_PATH}/nouveau`, query);
  const toGuard = (to: string, target: GuardPlace) => {
    const stash: Kept = { first, draft, version, object, key: typedKey, subject, target };
    keep(tenant.id, stashOf(workflow?.id ?? null), stash);
    // For whoever comes back with the button of the browser.
    history.replaceState(history.state, "", addressWith(location.pathname, query));
    unsaved.release();
    unsaved.leave(path(to));
  };

  const step =
    "step" in subject ? draft.steps.find(({ id }) => id === subject.step) : undefined;
  const way = subject.type === "way" ? step?.ways.find(({ id }) => id === subject.way) : undefined;
  const at = step ? `definition.steps[${draft.steps.indexOf(step)}]` : "";
  const wayAt = step && way ? `${at}.transitions[${step.ways.indexOf(way)}]` : "";

  const moment =
    subject.type === "action" || subject.type === "new action" ? subject.moment : "enter";
  const actions = step?.actions[moment] ?? [];
  const rank =
    subject.type === "action" ? actions.findIndex(({ id }) => id === subject.action) : -1;
  const action = actions[rank];
  const actionAt = `${at}.${moment === "enter" ? "actions" : "exit_actions"}[${rank}]`;
  // Only whoever can set services reads what they are given.
  const reads = can("schemas.write");
  const offers = useOffers(module.key, reads && workflow !== null);
  const relations = useRelations(object, action !== undefined);
  const services = Object.fromEntries((offers.data ?? []).map((one) => [one.name, one.labels]));
  // Even those out of reach: an action keeps the name of its event.
  const sent = Object.fromEntries(sendablesOf(allEvents).map((one) => [one.target, one.labels]));
  const startable = startablesOf(useAutomations().data ?? [], data.modules);
  const started = Object.fromEntries(startable.map((one) => [one.target, one.labels]));
  const textOf = (one: DraftAction) =>
    actionText(one, data.objects, { ...services, ...sent, ...started });
  const detailOf = ({ name, module: by }: ServiceOffer) => {
    if (by !== null) {
      const labels = data.modules.find(({ key }) => key === by)?.labels;
      return t.services.byModule(labels ? named(labels) : by);
    }
    if (name === START) return t.automations.byCrm;
    return name === CREATE ? texts.anyObject : texts.ofFollowed(objectText(data.objects, object));
  };
  /** All that a service has to know first is chosen. */
  const isReady =
    action !== undefined &&
    (offers.data?.find(({ name }) => name === action.service)?.context ??
      (action.service === SEND ? (["object", "event"] as const) : (["object"] as const))
    ).every((key) => action.context[key]);

  const also = guardSubjects(draft.starts, allEvents, data.objects, object);
  const starts = (
    <Starts
      starts={draft.starts}
      events={events}
      object={object}
      objects={data.objects}
      values={values}
      guards={data.guards}
      trip={{ object, back, from: name }}
      problem={problem}
      onChange={(starts) => change({ ...draft, starts })}
      onLeave={(to, start) => toGuard(to, { start })}
    />
  );

  const common = {
    form: toSave,
    lock: lock?.why,
    done,
    ...(!readOnly && { onSubmit: send }),
  };
  /** The buttons under any part of the workflow: all of it is saved together. */
  const footer = (others: string[], more: ReactNode) =>
    lock ? (
      lock.action
    ) : (
      <>
        <Others texts={others} />
        {workflow ? (
          <SaveButton changed={changed} busy={save.isPending} />
        ) : (
          <Button type="submit" primary busy={save.isPending}>
            {texts.submit}
          </Button>
        )}
        {more}
      </>
    );
  const told = (properties: Property[]) =>
    sorted(
      save.error && question === null && !unreachable
        ? { [refusal?.field ?? ""]: messageOf(save.error) }
        : {},
      // Those are told in the middle.
      [
        ...properties,
        ...(refusal?.field?.startsWith("definition.starts") ? [hidden("definition.starts")] : []),
        ...(way ? ["question", "roles"].map((key) => hidden(`${wayAt}.button.${key}`)) : []),
        ...(action && isReady && reads ? [hidden(`${actionAt}.values`)] : []),
      ],
    );

  function grid(): ReactNode {
    if (subject.type === "new step" && workflow) {
      return (
        <NewStep
          draft={draft}
          nameOf={nameOf}
          onAdd={(next, added) => {
            change(next);
            setSubject({ type: "step", step: added });
          }}
          onClose={() => setSubject({ type: "step", step: draft.steps[0]!.id })}
        />
      );
    }
    if (step && subject.type === "new action") {
      return (
        <Grid
          {...common}
          subject={`${at} ${moment} new action`}
          kind={texts.moments[moment]}
          title={texts.newAction}
          groups={[
            {
              key: "services",
              label: texts.chooseService,
              rows: {
                // A step has its own delays.
                items: offersOf((offers.data ?? []).filter(({ lasts }) => !lasts), module.key).map((offer) => ({
                  key: offer.name,
                  label: named(offer.labels),
                  detail: detailOf(offer),
                })),
                empty: offers.error ? messageOf(offers.error) : t.common.loading,
                onOpen: (service) => {
                  const added = newAction(draft, actions, called(service, object));
                  change(changedActions(draft, step, moment, [...actions, added]));
                  setSubject({ type: "action", step: step.id, moment, action: added.id });
                },
              },
            },
          ]}
          properties={[]}
          values={{}}
          footer={
            <Button onClick={() => setSubject({ type: "step", step: step.id })}>
              {t.common.cancel}
            </Button>
          }
        />
      );
    }
    if (step && action) {
      const part = actionPart({
        action,
        at: actionAt,
        objects: data.objects,
        possible: possible.map((one) => one.object),
        events: sendablesOf(events),
        automations: startable.filter((one) => reachOf(data.modules, module.key).includes(one.module)),
        guards: {
          guards: data.guards,
          back,
          from: name,
          onLeave: (to) => toGuard(to, { step: step.id, moment, action: action.id }),
        },
        object,
        service: services[action.service]
          ? named(services[action.service]!)
          : (texts.services[action.service] ?? action.service),
        readOnly,
      });
      const set = (more: Partial<DraftAction>) =>
        change(changedAction(draft, step, moment, action.id, more));
      const properties = readOnly
        ? part.properties
        : [...part.properties, part.guardProperty((guard) => set({ guard }))];
      const move = (by: -1 | 1) =>
        change(changedActions(draft, step, moment, movedAction(actions, action.id, by)));
      return (
        <PartGrid
          {...common}
          {...told(properties)}
          part={{ ...part, properties }}
          // Its rank changes, not what is shown.
          subject={`${at} ${moment} ${action.key}`}
          kind={texts.actionIn(rank + 1, texts.momentOf[moment](nameOf(step.id)))}
          title={textOf(action)}
          onChange={set}
          footer={(others) =>
            footer(
              others,
              <>
                <Button onClick={() => setSubject({ type: "step", step: step.id })}>
                  {texts.backToStep(nameOf(step.id))}
                </Button>
                {actions.length > 1 && (
                  <>
                    <Button idle={rank === 0} onClick={() => move(-1)}>
                      {texts.earlier}
                    </Button>
                    <Button idle={rank === actions.length - 1} onClick={() => move(1)}>
                      {texts.later}
                    </Button>
                  </>
                )}
                <Button
                  onClick={() => {
                    change(changedActions(draft, step, moment, actions.toSpliced(rank, 1)));
                    setSubject({ type: "step", step: step.id });
                  }}
                >
                  {texts.removeAction}
                </Button>
              </>,
            )
          }
        />
      );
    }
    if (step && way) {
      const set = (more: Parameters<typeof changedWay>[3]) =>
        change(changedWay(draft, step, way.id, more));
      const part = wayPart({
        tenant,
        way,
        at: wayAt,
        steps: draft.steps
          .filter(({ id }) => id !== step.id)
          .map(({ id }) => ({ id, name: nameOf(id) })),
        events,
        object,
        objects: data.objects,
        possible: possible.map((one) => one.object),
        values,
        guards: { guards: data.guards, back, from: name },
        readOnly,
        onGuard: (which, guard) => set(guardOfWay(way, which, guard)),
        onLeave: (to, which) => toGuard(to, { step: step.id, way: way.id, which }),
      });
      return (
        <PartGrid
          {...common}
          {...told(part.properties)}
          part={part}
          subject={wayAt}
          kind={texts.wayFrom(nameOf(step.id))}
          title={way.to === null ? texts.newWay : texts.way(nameOf(way.to))}
          onChange={set}
          footer={(others) =>
            footer(
              others,
              <>
                <Button onClick={() => setSubject({ type: "step", step: step.id })}>
                  {texts.backToStep(nameOf(step.id))}
                </Button>
                <Button
                  onClick={() => {
                    change(
                      changedStep(draft, step.id, {
                        ways: step.ways.filter(({ id }) => id !== way.id),
                      }),
                    );
                    setSubject({ type: "step", step: step.id });
                  }}
                >
                  {texts.removeWay}
                </Button>
              </>,
            )
          }
        />
      );
    }
    if (step && workflow) {
      const isFirst = step.id === draft.steps[0]!.id;
      const part = stepPart({
        tenant,
        step,
        first: isFirst,
        at,
        information: data.objects.find((one) => one.object === object)?.information ?? [],
        about: table ? ownName(table.one) : object,
        known,
        nameOf,
        readOnly,
        textOf,
        openAction: (moment, action) =>
          setSubject(
            action === null
              ? { type: "new action", step: step.id, moment }
              : { type: "action", step: step.id, moment, action },
          ),
        openWay: (id) => setSubject({ type: "way", step: step.id, way: id }),
      });
      return (
        <PartGrid
          {...common}
          {...told(part.properties)}
          part={part}
          subject={at}
          kind={texts.stepOf(name)}
          title={nameOf(step.id)}
          onChange={(more) => change(changedStep(draft, step.id, more))}
          footer={(others) =>
            footer(
              others,
              <>
                <Button
                  onClick={() => {
                    const added = newWay(step.ways);
                    change(changedStep(draft, step.id, { ways: [...step.ways, added] }));
                    setSubject({ type: "way", step: step.id, way: added.id });
                  }}
                >
                  {texts.addWay}
                </Button>
                {!isFirst && (
                  <Button
                    onClick={() => {
                      change(withoutStep(draft, step.id));
                      setSubject({ type: "step", step: draft.steps[0]!.id });
                    }}
                  >
                    {texts.deleteStep}
                  </Button>
                )}
              </>,
            )
          }
        />
      );
    }
    return workflowGrid();
  }

  function workflowGrid() {
    const [own] = languagesOf(tenant);
    const firstStep = draft.steps[0]!;
    const FIRST = "definition.steps[0].";
    const properties: Property[] = [
      ...textProperties(tenant, readOnly, LABELS, t.common.name),
      {
        key: "key",
        label: t.objects.key,
        group: "general",
        type: "text",
        code: true,
        required: !workflow,
        readOnly: readOnly || workflow !== null,
        ...(!workflow && { help: texts.keyHelp }),
      },
      {
        key: "object",
        label: texts.about,
        group: "general",
        type: "choice",
        required: true,
        readOnly: readOnly || workflow !== null,
        help: possible.length === 0 ? texts.noObject : workflow ? "" : texts.aboutHelp,
        choices: (workflow && table ? [table] : possible).map((one) => ({
          value: one.object,
          label: ownName(one.one),
        })),
      },
      ...(workflow
        ? []
        : ([
            {
              key: `${FIRST}labels.${own}`,
              label: texts.firstStep,
              group: "general",
              type: "text",
              required: true,
              readOnly,
            },
            {
              key: `${FIRST}key`,
              label: texts.firstStepKey,
              group: "general",
              type: "text",
              code: true,
              required: true,
              readOnly,
            },
          ] satisfies Property[])),
      {
        key: "multiple",
        label: texts.multiple,
        group: "general",
        type: "check",
        help: texts.multipleHelp,
        disabled: readOnly,
      },
      ...(workflow
        ? [
            {
              key: "in_progress",
              label: texts.inProgress,
              group: "general",
              type: "custom",
              render: ({ id }) => (
                <div id={id}>
                  <InProgress workflow={workflow} table={table} />
                </div>
              ),
            } satisfies Property,
          ]
        : []),
    ];
    const { placed, others } = told(properties);
    return (
      <Grid
        {...common}
        subject="workflow"
        kind={texts.kind(named(module.labels))}
        title={name}
        groups={[{ key: "general", label: t.objects.general }, ...translations(tenant)]}
        properties={properties}
        values={{
          ...nameValues(draft.labels),
          key: key || null,
          object: object || null,
          multiple: draft.multiple,
          ...nameValues(firstStep.labels, `${FIRST}labels.`),
          [`${FIRST}key`]: firstStep.key || null,
        }}
        errors={placed}
        onChange={(property: string, value: Value) => {
          const labels = renamed(draft.labels, property, value);
          if (labels) return change({ ...draft, labels });
          const ofStep = renamed(firstStep.labels, property, value, `${FIRST}labels.`);
          if (ofStep) return change(changedStep(draft, firstStep.id, { labels: ofStep }));
          if (property === `${FIRST}key`) {
            return change(changedStep(draft, firstStep.id, { key: String(value ?? "") }));
          }
          if (property === "multiple") return change({ ...draft, multiple: value === true });
          if (property === "object") {
            setObject(String(value ?? ""));
            // The events and the guards are about the other one.
            return change({ ...draft, starts: [newStart([])] });
          }
          if (property === "key") {
            setTypedKey(String(value ?? ""));
            change(draft);
          }
        }}
        footer={footer(
          others,
          workflow ? (
            <Button onClick={() => setQuestion("delete")}>{texts.delete}</Button>
          ) : (
            <LinkButton to={path(origin ?? pathToModule(module.key))}>{t.common.cancel}</LinkButton>
          ),
        )}
      />
    );
  }

  return (
    <>
      <Layout
        side={
          <ModuleSide structure={data.structure} modules={data.modules} module={module.key} />
        }
        path={`${pathname} ${JSON.stringify(subject)}`}
        grid={grid}
      >
        <div className="building stack">
          {refusal && unreachable && (
            <section role="alert" className="card stack tight">
              <h2>{texts.cannotSave}</h2>
              <p className="error">{messageOf(refusal)}</p>
              <p className="muted">{texts.outOfReachHelp}</p>
            </section>
          )}
          {workflow ? (
            <>
              {changed && <OnSaving workflow={workflow} version={version} table={table} />}
              {subject.type === "workflow" && !readOnly && starts}
              {action?.service === SEND && action.context.event && reads && (
                <SentEvent
                  target={action.context.event}
                  changed={{
                    object: "workflow",
                    id: workflow.id,
                    labels: draft.labels,
                    definition: definitionOf(draft),
                  }}
                />
              )}
              {step && action && isReady && reads && relations.data && (
                <ActionFields
                  // What is typed belongs to these fields.
                  key={`${step.id} ${moment} ${action.key} ${JSON.stringify(action.context)}`}
                  action={action}
                  moment={moment}
                  places={placesAt(
                    draft,
                    { step, moment, rank },
                    object,
                    relations.data,
                    allEvents,
                    data.objects,
                  )}
                  objects={data.objects}
                  guards={{ guards: data.guards, trip: { object, back, from: name }, also }}
                  step={step.labels}
                  example={
                    table?.target
                      ? { object, target: table.target, chosen: example, onChoose: setExample }
                      : null
                  }
                  readOnly={readOnly}
                  problem={(field) => problem(`${actionAt}.values.${field}`)}
                  onLeave={(to, field, rank) =>
                    toGuard(to, { step: step.id, moment, action: action.id, field, rank })
                  }
                  onChange={(values) =>
                    change(changedAction(draft, step, moment, action.id, { values }))
                  }
                />
              )}
              {step && way?.by === "button" && (
                <ButtonRules
                  key={wayAt}
                  rules={way}
                  insertables={insertablesOn(data.objects, object)}
                  readOnly={readOnly}
                  problem={(path) => problem(`${wayAt}.button.${path}`)}
                  onChange={(more) => change(changedWay(draft, step, way.id, more))}
                />
              )}
              <Diagram
                draft={draft}
                known={known}
                subject={subject}
                textOf={textOf}
                onOpen={setSubject}
              />
              {!readOnly && (
                <div>
                  <Button onClick={() => setSubject({ type: "new step" })}>
                    <Icon name="plus" size={16} /> {texts.addStep}
                  </Button>
                </div>
              )}
              <Versions workflow={workflow} table={table} />
            </>
          ) : (
            <>
              <p className="muted">{texts.intro}</p>
              {!readOnly && starts}
            </>
          )}
        </div>
      </Layout>
      {question === "conflict" && (
        <Dialog title={messageOf(save.error)} onClose={() => setQuestion(null)}>
          <p>{t.arrange.changedHelp}</p>
          <div className="row">
            <Button primary onClick={() => void again()}>
              {t.arrange.seeTheirs}
            </Button>
            <Button onClick={() => setQuestion(null)}>{t.arrange.stay}</Button>
          </div>
        </Dialog>
      )}
      {question === "delete" && (
        <Deletion
          name={name}
          what={texts.delete}
          error={remove.error}
          busy={remove.isPending}
          onConfirm={() => remove.mutate()}
          onClose={() => {
            setQuestion(null);
            remove.reset();
          }}
        >
          {texts.deleteHelp}
        </Deletion>
      )}
      {unsaved.dialog}
    </>
  );
}

/** Stands for what is told elsewhere on the page. */
const hidden = (key: string): Property => ({ key, label: "", group: "general", type: "text" });

/** The same thing once it is saved: things are found by their place, as their numbers change. */
function movedTo(subject: Subject, before: WorkflowDraft, after: WorkflowDraft): Subject {
  if (!("step" in subject)) return subject;
  const place = before.steps.findIndex(({ id }) => id === subject.step);
  const step = after.steps[place];
  if (!step) return { type: "workflow" };
  if (subject.type === "action") {
    const { moment } = subject;
    const rank = before.steps[place]!.actions[moment].findIndex(({ id }) => id === subject.action);
    const action = step.actions[moment][rank];
    if (action) return { type: "action", step: step.id, moment, action: action.id };
  }
  if (subject.type !== "way") return { type: "step", step: step.id };
  const rank = before.steps[place]!.ways.findIndex(({ id }) => id === subject.way);
  const way = step.ways[rank];
  return way ? { type: "way", step: step.id, way: way.id } : { type: "step", step: step.id };
}

type GridProps = Parameters<typeof Grid>[0];

function PartGrid<Of>({
  part,
  placed,
  others,
  footer,
  onChange,
  ...props
}: Pick<GridProps, "form" | "lock" | "done" | "onSubmit" | "subject" | "title" | "kind"> & {
  part: Part<Of>;
  placed: Record<string, string>;
  others: string[];
  footer: (others: string[]) => ReactNode;
  onChange: (more: Partial<Of>) => void;
}) {
  return (
    <Grid
      {...props}
      groups={part.groups}
      properties={part.properties}
      values={part.values}
      errors={placed}
      onChange={(key, value) => {
        const more = part.changed(key, value);
        if (more) onChange(more);
      }}
      footer={footer(others)}
    />
  );
}

type Table = Building["structure"]["tables"][number] | undefined;

/** What saving does to the records that follow it. */
function OnSaving({
  workflow: { in_progress },
  version,
  table,
}: {
  workflow: WorkflowDetail;
  version: number;
  table: Table;
}) {
  const texts = t.workflows;
  return (
    <section className="card stack tight" aria-label={texts.onSaving}>
      <h2>{texts.onSaving}</h2>
      <p>{texts.makesVersion(version + 1)}</p>
      {in_progress?.map((one) => (
        <p key={one.version}>
          {texts.finishOn(one.records, recordsText(one.records, table), one.version)}
        </p>
      ))}
    </section>
  );
}

function InProgress({
  workflow: { in_progress, version },
  table,
}: {
  workflow: WorkflowDetail;
  table: Table;
}) {
  const texts = t.workflows;
  if (!in_progress) return <span className="muted">{texts.notSeen}</span>;
  if (in_progress.length === 0) return <span className="muted">{recordsText(0, table)}</span>;
  return (
    <ul>
      {in_progress.map((one) => (
        <li key={one.version}>
          {in_progress.length === 1 && one.version === version
            ? recordsText(one.records, table)
            : texts.onVersion(one.version, recordsText(one.records, table))}
        </li>
      ))}
    </ul>
  );
}

/** Its name, and how one gets there. The rest is set once it is in the diagram. */
function NewStep({
  draft,
  nameOf,
  onAdd,
  onClose,
}: {
  draft: WorkflowDraft;
  nameOf: (step: number | null) => string;
  onAdd: (draft: WorkflowDraft, added: number) => void;
  onClose: () => void;
}) {
  const texts = t.workflows;
  const { tenant } = useTenant();
  const [own] = languagesOf(tenant);
  const [labels, setLabels] = useState<Labels>({});
  const [typedKey, setTypedKey] = useState<string | null>(null);
  const [after, setAfter] = useState(draft.steps.at(-1)!.id);
  const [button, setButton] = useState<Labels>({});
  const [asked, setAsked] = useState(false);
  const taken = draft.steps.map((step) => step.key);
  const key = typedKey ?? keyOf(labels, taken, objectKeyFor);
  const BUTTON = "button.";
  // The server says the same, but only when all of it is saved.
  const problems: Record<string, string> = {
    ...(!labels[own]?.trim() && { [LABELS + own]: t.reasons.required }),
    ...(!key
      ? { key: t.reasons.required }
      : !/^[a-z][a-z0-9_]*$/.test(key)
        ? { key: t.reasons.key_format }
        : taken.includes(key) && { key: t.reasons.step_key_taken({ key }) }),
    ...(!button[own]?.trim() && { [BUTTON + own]: t.reasons.required }),
  };
  const line = { group: "general", required: true } as const;
  return (
    <Grid
      subject="new step"
      title={texts.newStep}
      groups={[{ key: "general", label: t.objects.general }]}
      properties={[
        { ...line, key: LABELS + own, label: t.common.name, type: "text" },
        { ...line, key: "key", label: t.objects.key, type: "text", code: true, help: texts.keyHelp },
        {
          ...line,
          key: "after",
          label: texts.after,
          type: "choice",
          choices: draft.steps.map(({ id }) => ({ value: String(id), label: nameOf(id) })),
        },
        { ...line, key: BUTTON + own, label: texts.buttonToGo, type: "text" },
      ]}
      values={{
        ...nameValues(labels),
        key: key || null,
        after: String(after),
        ...nameValues(button, BUTTON),
      }}
      errors={asked ? problems : {}}
      onChange={(property, value) => {
        if (property === "key") return setTypedKey(String(value ?? ""));
        if (property === "after") return setAfter(value === null ? after : Number(value));
        setLabels(renamed(labels, property, value) ?? labels);
        setButton(renamed(button, property, value, BUTTON) ?? button);
      }}
      onSubmit={() => {
        setAsked(true);
        if (Object.keys(problems).length > 0) return;
        const step = { ...newStep(draft.steps), key, labels };
        onAdd(withStep(draft, step, after, button), step.id);
      }}
      footer={
        <>
          <Button type="submit" primary>
            {texts.submitStep}
          </Button>
          <Button onClick={onClose}>{t.common.cancel}</Button>
        </>
      }
    />
  );
}
