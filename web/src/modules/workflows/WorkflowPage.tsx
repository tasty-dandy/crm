/** Setting a workflow in « Modules »: what starts it, its steps, and what can happen at each. */
import { type ReactNode, useEffect, useRef, useState } from "react";
import { Navigate, useLocation, useParams, useSearchParams } from "react-router";
import type { Action } from "../../api/types/Action.ts";
import type { Labels } from "../../api/types/Labels.ts";
import type { OwnModule } from "../../api/types/OwnModule.ts";
import type { ServiceOffer } from "../../api/types/ServiceOffer.ts";
import type { Workflow } from "../../api/types/Workflow.ts";
import type { WorkflowDeed } from "../../api/types/WorkflowDeed.ts";
import type { WorkflowDetail } from "../../api/types/WorkflowDetail.ts";
import type { WorkflowEvent } from "../../api/types/WorkflowEvent.ts";
import type { WorkflowInput } from "../../api/types/WorkflowInput.ts";
import type { WorkflowMoment } from "../../api/types/WorkflowMoment.ts";
import type { WorkflowUpdate } from "../../api/types/WorkflowUpdate.ts";
import { ApiError } from "../../api/error.ts";
import { languagesOf } from "../../core/languages.ts";
import { plain } from "../../core/eventSearch.ts";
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
import { type History, NOTHING, recorded } from "../../ui/history.ts";
import { Icon } from "../../ui/Icon.tsx";
import { useTyping } from "../../ui/typing.ts";
import { useUndoing } from "../../ui/useUndoing.ts";
import { ButtonRules } from "../buttons/ButtonRules.tsx";
import { insertablesOn } from "../buttons/sources.ts";
import type { Known as Values } from "../guards/definition.ts";
import { useKnown } from "../guards/queries.ts";
import type { Returned } from "../guards/roundTrip.ts";
import { useApplicationEvents } from "../events/queries.ts";
import { type MadeEvent, newEventPath } from "../events/roundTrip.ts";
import type { Choice } from "../records/Picker.tsx";
import { objectKeyFor, placeKeyFor } from "../schemas/keys.ts";
import {
  Deletion,
  Grid,
  LABELS,
  nameValues,
  newNameProperties,
  newTranslations,
  renamed,
  translations,
} from "../schemas/objects/Grid.tsx";
import { Layout } from "../schemas/objects/Layout.tsx";
import { objectsOf } from "../schemas/objects/model.ts";
import { READ_ONLY } from "../schemas/objects/ListGrid.tsx";
import { useModuleLock } from "../schemas/objects/ModuleGrid.tsx";
import { englishName, keyOf, namesToSend } from "../schemas/objects/naming.ts";
import { reachOf } from "../schemas/objects/needs.ts";
import { pathToModule } from "../schemas/objects/place.ts";
import { type Arrival, useDeleting } from "../schemas/objects/scope.ts";
import { offersOf } from "../services/offers.ts";
import { useOffers } from "../services/queries.ts";
import { sorted } from "../widgets/arrange/editor.ts";
import { Others } from "../widgets/arrange/grids.tsx";
import { type Building, useBuilding } from "../widgets/arrange/queries.ts";
import { MODULE } from "../widgets/roundTrip.ts";
import { workflowPath, WORKFLOWS_PATH } from "./address.ts";
import {
  actionText,
  called,
  CREATE,
  maybeNobody,
  objectText,
  placesAt,
  readsPerson,
  withGuardIn,
  SEND,
  START,
} from "./actions.ts";
import { useAutomations } from "./automations/queries.ts";
import { startablesOf } from "./automations/starting.ts";
import { ActionFields } from "./ActionFields.tsx";
import { Asking } from "./Asking.tsx";
import { firstView, type View, Views } from "./Canvas.tsx";
import { Diagram } from "./Diagram.tsx";
import {
  addedCase,
  changedAction,
  changedActions,
  changedCase,
  changedEvent,
  changedStep,
  definitionOf,
  type DraftAction,
  type DraftEvent,
  draftOf,
  type DraftStep,
  eventLike,
  inTime,
  linked,
  LISTS,
  movedAction,
  neighbourOf,
  newAction,
  newCase,
  newEvent,
  newRecords,
  newStart,
  newStep,
  placedAt,
  rankOf,
  savedDraft,
  settledIn,
  type Subject,
  subjectOf,
  withGuardedWay,
  withoutExit,
  withoutStep,
  withWay,
  type WorkflowDraft,
} from "./draft.ts";
import { actionPart, type CaseGuard, eventPart, guardOfCase, type Part, stepPart, textProperties } from "./grids.tsx";
import type { ArrivalChoice } from "./eventTree.ts";
import { type Link, LinkDialog, type LinkGuard } from "./LinkDialog.tsx";
import { ModuleSide } from "../schemas/objects/ModuleSide.tsx";
import {
  addressOf,
  usePersonFields,
  useRelations,
  useSingles,
  useWorkflowActions,
  useWorkflowChange,
  useWorkflowEvents,
  useWorkflows,
  WORKFLOWS,
} from "./queries.ts";
import { Missing, Schema } from "./Schema.tsx";
import { isLike } from "./search.ts";
import { sendablesOf, sendsIt } from "./sending.ts";
import { SentEvent } from "./SentEvent.tsx";
import { findingOf, firstAim, guardSubjects } from "./origins.ts";
import { Starts } from "./Starts.tsx";
import { Versions } from "./Versions.tsx";
import { happensText, type Known, recordsText } from "./words.ts";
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
  actions: Act[];
  again: () => Promise<unknown>;
}

type Act = Action<WorkflowDeed>;

function Frame({ children }: { children: (loaded: Loaded) => ReactNode }) {
  const [building, workflows, events] = [useBuilding(), useWorkflows(), useWorkflowEvents()];
  const [values, actions] = [useKnown(), useWorkflowActions()];
  const again = () =>
    Promise.all([
      building.refetch(),
      workflows.refetch(),
      events.refetch(),
      values.refetch(),
      actions.refetch(),
    ]);
  // Someone may have changed a workflow since they were last read.
  if (!building.data || !workflows.data || !workflows.isFetchedAfterMount || !events.data || !values.data || !actions.data) {
    const error =
      building.error ?? workflows.error ?? events.error ?? values.error ?? actions.error;
    return error ? <LoadFailure error={error} retry={() => void again()} /> : <Loading />;
  }
  return children({
    data: building.data,
    workflows: workflows.data,
    events: events.data,
    values: values.data,
    actions: actions.data,
    again,
  });
}

/** Where the guard being made goes. */
type GuardPlace =
  | { start: number }
  | { step: number; event: number; case: number; which: CaseGuard }
  /** An event of the company is being made instead: what arrives at this step. */
  /** `button`: people can do it too. */
  | { arrival: number; to?: number | undefined }
  | { step: number; moment: WorkflowMoment; action: number }
  /** A case of the text of a field. */
  | { step: number; moment: WorkflowMoment; action: number; field: string; rank: number };

/** What was there before a change, and what was chosen then. */
interface Moment {
  draft: WorkflowDraft;
  object: string;
  subject: Subject;
}

/** What is kept while someone makes a guard, or an event. */
interface Kept {
  /** None when it was kept before there were any. */
  changes?: History<Moment>;
  /** The one that someone was looking at. */
  view: View;
  first: WorkflowDraft;
  draft: WorkflowDraft;
  version: number;
  object: string;
  subject: Subject;
  target: GuardPlace;
}

interface Back extends Returned, MadeEvent {}

const stashOf = (id: string | null) => `workflow.${id ?? "new"}`;

function withGuard(draft: WorkflowDraft, target: GuardPlace, guard: string): WorkflowDraft {
  if ("start" in target) {
    const starts = draft.starts.map((one) => (one.id === target.start ? { ...one, guard } : one));
    return { ...draft, starts };
  }
  if ("arrival" in target) return draft;
  const step = draft.steps.find(({ id }) => id === target.step);
  if (!step) return draft;
  if ("event" in target) {
    const event = step.events.find(({ id }) => id === target.event);
    const one = event?.cases.find(({ id }) => id === target.case);
    if (!event || !one) return draft;
    const more = guardOfCase(one, target.which, guard);
    return changedEvent(draft, step, event.id, changedCase(event, one.id, more));
  }
  const { moment, action: id } = target;
  if (!("field" in target)) return changedAction(draft, step, moment, id, { guard });
  const values = step.actions[moment].find((action) => action.id === id)?.values;
  const fill = withGuardIn(values?.[target.field], target.rank, guard);
  if (!fill) return draft;
  return changedAction(draft, step, moment, id, { values: { ...values, [target.field]: fill } });
}

/** The step with one more thing that can arrive, and which one it is. */
function withEvent(
  draft: WorkflowDraft,
  id: number,
  more: Partial<DraftEvent>,
  /** Where it leads, if that is known already. */
  to?: number,
) {
  const step = draft.steps.find((one) => one.id === id);
  if (!step) return null;
  const added = newEvent(step.events, more);
  // Two at a step are never about the same thing.
  const there = eventLike(step, added);
  const its = there ?? added;
  const led = to === undefined ? its : { ...its, ...withWay(its, to, its.cases[0]?.records ?? null) };
  const subject: Subject = { type: "event", step: id, event: its.id };
  return {
    subject,
    draft: there
      ? changedEvent(draft, step, there.id, led)
      : changedStep(draft, id, { events: [...step.events, led] }),
  };
}

/** Where the server has the first step, and its names. */
const FIRST = "definition.steps[0].";
const FIRST_LABELS = `${FIRST}labels.`;

/** Nothing but a first step, that is named with the workflow. */
const EMPTY: WorkflowDraft = {
  labels: {},
  multiple: false,
  starts: [newStart([])],
  steps: [newStep([])],
  places: {},
};

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

function Editing({
  data,
  events: allEvents,
  values,
  actions: deeds,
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
  const [arrived] = useState(() => {
    const event = (state as Back | null)?.event;
    return resumed && event && "arrival" in resumed.target
      ? withEvent(
          resumed.draft,
          resumed.target.arrival,
          { event },
          resumed.target.to,
        )
      : null;
  });
  const [draft, setDraft] = useState(() => {
    if (!resumed) return first;
    if (arrived) return arrived.draft;
    const guard = (state as Back | null)?.guard;
    return guard ? withGuard(resumed.draft, resumed.target, guard) : resumed.draft;
  });
  const [version, setVersion] = useState(resumed?.version ?? workflow?.version ?? 0);
  const [object, setObject] = useState(
    resumed?.object ?? workflow?.object ?? 
      (possible.find(({ block }) => block === module.key) ?? possible[0])?.object ??
      "",
  );
  const [subject, setSubject] = useState<Subject>(
    arrived?.subject ??
      resumed?.subject ??
      (workflow ? { type: "step", step: first.steps[0]!.id } : { type: "workflow" }),
  );
  /** What is looked for among the events. */
  const [search, setSearch] = useState("");
  /** The record that texts are tried on. */
  const [example, setExample] = useState<Choice | null>(null);
  const [view, setView] = useState<View>(() => resumed?.view ?? firstView());
  /** The steps between which someone just drew an arrow. */
  const [link, setLink] = useState<{ from: number; to: number } | null>(null);
  const [announced, setAnnounced] = useState("");
  const [question, setQuestion] = useState<"conflict" | "delete step" | null>(null);
  const [asksDelete, setAsksDelete] = useDeleting();
  const [done, setDone] = useState((state as Arrival | null)?.notice ?? null);
  const changed = !same(draft, first);
  /** Moving a step changes nothing for the records. */
  const isNewVersion = !same({ ...draft, places: {} }, { ...first, places: {} });
  const toSave = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(changed, toSave);
  const key = workflow?.key ?? keyOf(draft.labels, [], objectKeyFor);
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
  /** At a step, those of what leads to the record too. */
  const arrivals = allEvents.filter(
    (one) =>
      events.includes(one) ||
      (one.module === null &&
        reach.includes(objects.find(({ object }) => object === one.of)?.block ?? "") &&
        findingOf(one, data.objects, object) !== null),
  );
  const own = useApplicationEvents(workflow !== null).data?.own;
  /** Those of the company that nobody sends yet, this workflow included. */
  const unsent = new Set(
    (own ?? [])
      .filter(({ sent_by }) => sent_by.length === 0)
      .map(({ key }) => `event.${key}`)
      .filter((name) => !sendsIt(draft, name)),
  );
  const nameOf = (id: number | null) => {
    const step = draft.steps.find((one) => one.id === id);
    return step ? named(step.labels) || texts.unnamed : texts.toChoose;
  };

  const stepsBut = (step: DraftStep) =>
    draft.steps.filter(({ id }) => id !== step.id).map(({ id }) => ({ id, name: nameOf(id) }));

  const [adding, changing, deleting] = (["add", "change", "delete"] as const).map(
    (key) => deeds.find((one) => one.key === key)!,
  ) as [Act, Act, Act];
  const { sends, keeps } = useTyping(draft, setDraft, setFirst);
  const save = useWorkflowChange<void, Workflow>(
    ({ perform }) => {
      sends(draft);
      if (workflow) {
        const { labels, places } = draft;
        const update: WorkflowUpdate = { version, labels, definition: definitionOf(draft), places };
        return perform(changing, "PUT", addressOf(workflow), update);
      }
      const labels = namesToSend(tenant, draft.labels, LABELS);
      const step = draft.steps[0]!;
      const named = { labels: namesToSend(tenant, step.labels, FIRST_LABELS) };
      const definition = definitionOf(changedStep(draft, step.id, named));
      const input: WorkflowInput = { key, labels, object, definition, places: {} };
      return perform(adding, "POST", `${WORKFLOWS}/${module.key}`, input);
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
        setVersion(saved.version);
        undoing.forget();
        setDone(keeps((sent) => savedDraft(sent, saved)) ? texts.saved : null);
      },
    },
  );
  const remove = useWorkflowChange<void>(
    ({ perform }) => perform(deleting, "DELETE", addressOf(workflow!)),
    {
      onSaved: unsaved.release,
      onDone: () => unsaved.leave(path(pathToModule(module.key)), { replace: true }),
    },
  );
  /** Something was changed since it was sent. */
  const touched = useRef(false);
  const send = () => {
    if (save.isPending) return;
    touched.current = false;
    save.mutate(undefined, {
      onError: (error) => {
        const { reason, field } = error instanceof ApiError ? error : {};
        if (reason?.reason === "workflow_changed") setQuestion("conflict");
        // It is about what is not there any more: whoever goes on stays where they are.
        else if (touched.current) save.reset();
        // Shows where it is.
        else if (workflow && field) setSubject(subjectOf(field, draft));
      },
    });
  };
  const undoing = useUndoing<Moment>({
    start: () => {
      if (!resumed) return NOTHING;
      const changes = resumed.changes ?? NOTHING;
      const before = { draft: resumed.draft, object: resumed.object, subject: resumed.subject };
      // What was made on the way is one more change.
      return draft === resumed.draft ? changes : recorded(changes, before);
    },
    now: { draft, object, subject },
    onStep: (moment, way) => {
      touched.current = true;
      setDraft(moment.draft);
      setObject(moment.object);
      // Where it changed.
      setSubject(settledIn(moment.draft, moment.subject));
      setDone(null);
      if (save.error) save.reset();
      setAnnounced(way === "undo" ? t.arrange.undone : t.arrange.redone);
    },
    onNothing: (way) =>
      setAnnounced(way === "undo" ? t.arrange.nothingToUndo : t.arrange.nothingToRedo),
    isBusy: save.isPending,
    isOff: readOnly,
    isApart: subject.type === "new step",
  });
  const change = (next: WorkflowDraft) => {
    undoing.remember();
    touched.current = true;
    setDraft(next);
    setDone(null);
    if (save.error) save.reset();
  };

  const askRemoving = (id: number) => {
    setSubject({ type: "step", step: id });
    setQuestion("delete step");
  };
  const removeStep = (gone: DraftStep) => {
    change(withoutStep(draft, gone.id));
    setSubject({ type: "step", step: draft.steps[0]!.id });
  };

  const refusal = question === null && save.error instanceof ApiError ? save.error : null;
  const unreachable = refusal?.reason?.reason === "step_out_of_reach";

  const query = new URLSearchParams(
    workflow ? {} : { [MODULE]: module.key, ...(origin && { [ORIGIN]: origin }) },
  );
  query.set(RESUMED, "1");
  const back = addressWith(workflow ? workflowPath(workflow.id) : `${WORKFLOWS_PATH}/nouveau`, query);
  /** `more`: what was changed just before, that is still to be shown. */
  const toMake = (to: string, target: GuardPlace, more?: { draft: WorkflowDraft; subject: Subject }) => {
    const changes = more ? recorded(undoing.changes, { draft, object, subject }) : undoing.changes;
    const now = more ?? { draft, subject };
    const stash: Kept = { first, version, object, target, view, changes, ...now };
    keep(tenant.id, stashOf(workflow?.id ?? null), stash);
    // For whoever comes back with the button of the browser.
    history.replaceState(history.state, "", addressWith(location.pathname, query));
    unsaved.release();
    unsaved.leave(path(to));
  };

  const step =
    "step" in subject ? draft.steps.find(({ id }) => id === subject.step) : undefined;
  const happening =
    subject.type === "event" ? step?.events.find(({ id }) => id === subject.event) : undefined;
  const at = step ? `definition.steps[${draft.steps.indexOf(step)}]` : "";
  const firstRank = step && happening ? rankOf(step, happening.id) : 0;
  /** Where one of the cases of what happens is. */
  const caseAt = (rank: number) => `${at}.transitions[${firstRank + rank}]`;
  // All the cases of an event have the same sentence: it is only shown once.
  const field = happening
    ? refusal?.field?.replace(/\.transitions\[\d+\]\.otherwise\./, `${caseAt(0).slice(at.length)}.otherwise.`)
    : refusal?.field;
  const problem = (place: string) => (refusal && field === place ? messageOf(refusal) : null);

  const moment =
    subject.type === "action" || subject.type === "new action" ? subject.moment : "enter";
  const actions = step?.actions[moment] ?? [];
  const rank =
    subject.type === "action" ? actions.findIndex(({ id }) => id === subject.action) : -1;
  const action = actions[rank];
  const actionAt = `${at}.${LISTS[moment]}[${rank}]`;
  /** As they are done: the server keeps them as they were added. */
  const turn = action ? inTime(actions).indexOf(action) : -1;
  // Only whoever can set services reads what they are given.
  const singles = useSingles(object, happening?.matches !== undefined && happening.matches !== null);
  const reads = can("schemas.write");
  const offers = useOffers(module.key, reads && workflow !== null);
  const relations = useRelations(object, action !== undefined);
  const person = usePersonFields();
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
      onLeave={(to, start) => toMake(to, { start })}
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
            {ownName(adding.names)}
          </Button>
        )}
        {more}
      </>
    );
  const told = (properties: Property[]) =>
    sorted(
      save.error && question === null && !unreachable
        ? { [field ?? ""]: messageOf(save.error) }
        : {},
      // Those are told in the middle.
      [
        ...properties,
        ...(refusal?.field?.startsWith("definition.starts") ? [hidden("definition.starts")] : []),
        ...(happening ? ["question", "roles", "asks"].map((key) => hidden(`${caseAt(0)}.button.${key}`)) : []),
        ...Object.keys(happening?.follows ?? {}).map((from) => hidden(`${caseAt(0)}.follows.${from}`)),
        ...(action && isReady && reads ? [hidden(`${actionAt}.values`)] : []),
      ],
    );

  /** All that can arrive at a step, by where it comes from. */
  const arrivalsAt = (step: DraftStep) => {
    const there = { detail: texts.alreadyThere };
    const rowsOf = (those: WorkflowEvent[]) =>
      those.map(({ name, object, labels }) => ({
        key: name,
        label: t.workflows.eventOf(named(object), named(labels)),
        of: named(object),
        name: named(labels),
        ...(eventLike(step, { by: "event", event: name }) && there),
      }));
    const crm = arrivals.filter((one) => one.module === null);
    const items: (Omit<ArrivalChoice, "group"> & { detail?: string })[] = [
      {
        key: "records",
        label: texts.recordsReady,
        ...(eventLike(step, { by: "records", event: "" }) && there),
      },
      ...rowsOf(crm.filter((one) => one.about.includes(object))),
    ];
    return [
      { key: "record", label: texts.onRecord, items },
      {
        key: "linked",
        label: texts.arriving.onLinked,
        items: rowsOf(crm.filter((one) => !one.about.includes(object))),
      },
      {
        key: "company",
        label: texts.ofCompany,
        items: rowsOf(arrivals.filter((one) => one.module !== null)),
      },
    ];
  };
  /** With one of them more. `to`: where it leads, if that is known already. */
  const withArrival = (before: WorkflowDraft, step: number, by: string, to?: number) => {
    const moreOf = (): Partial<DraftEvent> => {
      if (by === "records") {
        const records = newRecords(possible[0]?.object ?? "");
        return { by, cases: [newCase([], { records })] };
      }
      const event = arrivals.find(({ name }) => name === by);
      return { by: "event", event: by, ...firstAim(event, data.objects, object) };
    };
    return withEvent(before, step, moreOf(), to);
  };
  const open = (next: { draft: WorkflowDraft; subject: Subject } | null) => {
    if (!next) return;
    if (!same(next.draft, draft)) change(next.draft);
    setSubject(next.subject);
    setSearch("");
  };
  const choicesAt = (step: DraftStep, to: number): ArrivalChoice[] =>
    arrivalsAt(step).flatMap(({ label: group, items }) =>
      items
        // Waiting for records never leads to the same step: it would go round without end.
        .filter(({ key }) => key !== "records" || to !== step.id)
        .map((item) => ({ ...item, group })),
    );
  /** One more arrow for what already leads somewhere: a guard tells them apart. */
  const guardedLink = (step: DraftStep, to: number, by: string, { key, which }: LinkGuard) => {
    const { event, guarded } = withGuardedWay(eventLike(step, { by: "event", event: by })!, to, key, which);
    return {
      draft: changedEvent(draft, step, event.id, event),
      subject: { type: "event", step: step.id, event: event.id } satisfies Subject,
      guarded,
    };
  };
  /** Adds the arrow that someone asked for between two steps, and opens it. */
  const addLink = (step: DraftStep, to: number, { event, expiration, guard }: Link) => {
    if (event && guard) return open(guardedLink(step, to, event, guard));
    if (expiration) return open(linked(draft, step, to, { by: "expiration", after: expiration }, null));
    if (event) open(withArrival(draft, step.id, event, to));
  };
  /** Leaves to make an event of the company, that arrives at this step. */
  const makeArrival = (step: DraftStep, wanted: string, to?: number) =>
    toMake(
      newEventPath({
        module: module.key,
        // Only one that is saved has arrows.
        workflow: workflow?.key ?? "",
        name: wanted,
        back,
        from: name,
      }),
      { arrival: step.id, to },
    );

  function grid(): ReactNode {
    if (subject.type === "new step" && workflow) {
      return (
        <NewStep
          draft={draft}
          onAdd={(next, added) => {
            const { at } = subject;
            change(at ? placedAt(next, added, at.place, at.places) : next);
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
                  const added = newAction(draft, actions, {
                    ...called(service, object),
                    ...(moment === "during" && { after: { amount: 1, unit: "day" } }),
                  });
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
          onLeave: (to) => toMake(to, { step: step.id, moment, action: action.id }),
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
          kind={texts.actionIn(turn + 1, texts.momentOf[moment](nameOf(step.id)))}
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
                    <Button idle={!neighbourOf(actions, action.id, -1)} onClick={() => move(-1)}>
                      {texts.earlier}
                    </Button>
                    <Button idle={!neighbourOf(actions, action.id, 1)} onClick={() => move(1)}>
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
    if (step && subject.type === "new event") {
      const sections = arrivalsAt(step).map((section) => ({
        ...section,
        items: section.items.filter(({ label }) => isLike(label, search)),
      }));
      const wanted = search.trim();
      const isMissing = wanted !== "" && !allEvents.some(
        ({ module, labels }) => module !== null && plain(named(labels)) === plain(wanted),
      );
      return (
        <Grid
          {...common}
          subject={`${at} new event`}
          kind={texts.canHappenAt(nameOf(step.id))}
          title={texts.addEvent}
          groups={[
            { key: "search", label: texts.arriving.choose },
            ...sections
              .filter(({ items }) => items.length > 0)
              .map(({ key, label, items }) => ({
                key,
                label,
                rows: { items, empty: "", onOpen: (by: string) => open(withArrival(draft, step.id, by)) },
              })),
            ...(isMissing && !readOnly
              ? [
                  {
                    key: "missing",
                    label: texts.arriving.missing,
                    rows: {
                      items: [{ key: "create", label: `+ ${texts.arriving.create(wanted)}` }],
                      empty: "",
                      onOpen: () => makeArrival(step, wanted),
                    },
                  },
                ]
              : []),
          ]}
          properties={[
            { key: "search", label: texts.arriving.search, group: "search", type: "text" },
          ]}
          values={{ search }}
          onChange={(_, value) => setSearch(String(value ?? ""))}
          footer={
            <Button onClick={() => setSubject({ type: "step", step: step.id })}>
              {t.common.cancel}
            </Button>
          }
        />
      );
    }
    if (step && happening) {
      const set = (more: Partial<DraftEvent>) =>
        change(changedEvent(draft, step, happening.id, more));
      const part = eventPart({
        tenant,
        step,
        event: happening,
        at: caseAt,
        steps: [
          ...stepsBut(step),
          // By itself, it would go round without end.
          ...(happening.by === "records"
            ? []
            : [{ id: step.id, name: texts.schema.itself(nameOf(step.id)) }]),
        ],
        events: arrivals,
        object,
        objects: data.objects,
        possible: possible.map((one) => one.object),
        values,
        singles: singles.data ?? [],
        unsent: unsent.has(happening.event),
        guards: { guards: data.guards, back, from: name, also },
        readOnly,
        problem,
        onChange: set,
        onLeave: (to, one, which) =>
          toMake(to, { step: step.id, event: happening.id, case: one, which }),
      });
      const records = happening.by === "records" ? newRecords(possible[0]?.object ?? "") : null;
      return (
        <PartGrid
          {...common}
          {...told(part.properties)}
          part={part}
          subject={`${at} event ${happening.id}`}
          kind={texts.canHappenAt(nameOf(step.id))}
          title={happensText(known, happening)}
          onChange={set}
          footer={(others) =>
            footer(
              others,
              <>
                <Button onClick={() => set(addedCase(happening, { records }))}>
                  {texts.texts.addCase}
                </Button>
                <Button onClick={() => setSubject({ type: "step", step: step.id })}>
                  {texts.backToStep(nameOf(step.id))}
                </Button>
                <Button
                  onClick={() => {
                    const events = step.events.filter(({ id }) => id !== happening.id);
                    change(changedStep(draft, step.id, { events }));
                    setSubject({ type: "step", step: step.id });
                  }}
                >
                  {texts.removeEvent}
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
        steps: stepsBut(step),
        readOnly,
        textOf,
        openAction: (moment, action) =>
          setSubject(
            action === null
              ? { type: "new action", step: step.id, moment }
              : { type: "action", step: step.id, moment, action },
          ),
        openEvent: (id) => setSubject({ type: "event", step: step.id, event: id }),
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
                <Button onClick={() => setSubject({ type: "new event", step: step.id })}>
                  {texts.addEvent}
                </Button>
                {!isFirst && (
                  <Button
                    onClick={() => setQuestion("delete step")}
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
    const properties: Property[] = [
      ...(workflow
        ? textProperties(tenant, readOnly, LABELS, t.common.name)
        : newNameProperties(tenant, readOnly)),
      {
        ...READ_ONLY,
        key: "key",
        label: t.objects.key,
        code: true,
        ...(!workflow && { help: t.objects.keyHelp }),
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
              key: FIRST_LABELS + own,
              label: texts.firstStep,
              group: "general",
              type: "text",
              required: true,
              readOnly,
            },
            ...englishName(tenant, readOnly, FIRST_LABELS, texts.firstStepEnglish),
            { ...READ_ONLY, key: `${FIRST}key`, label: texts.firstStepKey, code: true },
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
        making={!workflow}
        kind={texts.kind(named(module.labels))}
        title={name}
        groups={[{ key: "general", label: t.objects.general }, ...(workflow ? translations : newTranslations)(tenant)]}
        properties={properties}
        values={{
          ...nameValues(draft.labels),
          key: key || null,
          object: object || null,
          multiple: draft.multiple,
          ...nameValues(firstStep.labels, FIRST_LABELS),
          [`${FIRST}key`]: firstStep.key || null,
        }}
        errors={placed}
        onChange={(property: string, value: Value) => {
          const labels = renamed(draft.labels, property, value);
          if (labels) return change({ ...draft, labels });
          const ofStep = renamed(firstStep.labels, property, value, FIRST_LABELS);
          if (ofStep) {
            const its = { labels: ofStep, key: keyOf(ofStep, [], objectKeyFor) };
            return change(changedStep(draft, firstStep.id, its));
          }
          if (property === "multiple") return change({ ...draft, multiple: value === true });
          if (property === "object") {
            setObject(String(value ?? ""));
            // The events and the guards are about the other one.
            return change({ ...draft, starts: [newStart([])] });
          }
        }}
        footer={footer(
          others,
          workflow ? (
            <Button danger onClick={() => setAsksDelete(true)}>{ownName(deleting.names)}</Button>
          ) : (
            <LinkButton to={path(origin ?? pathToModule(module.key))}>{t.common.cancel}</LinkButton>
          ),
        )}
      />
    );
  }

  const linking = draft.steps.find(({ id }) => id === link?.from);
  const isDrawn = workflow !== null && view === "chart";
  /** What needs more room than the grid. Under the schema, that stays where it is at each click. */
  const settings = workflow && (
    <>
      {isNewVersion && <OnSaving workflow={workflow} version={version} table={table} />}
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
          key={`${undoing.turns} ${step.id} ${moment} ${action.key} ${JSON.stringify(action.context)}`}
          action={action}
          moment={moment}
          places={placesAt(
            draft,
            { step, moment, rank: turn },
            object,
            relations.data,
            allEvents,
            data.objects,
            person.data,
            offers.data,
          )}
          warning={
            readsPerson(action.values) && maybeNobody(draft, step, moment) ? texts.nobody : null
          }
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
            toMake(to, { step: step.id, moment, action: action.id, field, rank })
          }
          onChange={(values) =>
            change(changedAction(draft, step, moment, action.id, { values }))
          }
        />
      )}
      {step && happening?.by === "button" && (
        <ButtonRules
          key={`${at} ${happening.id}`}
          rules={happening}
          asks={happening.asks.length > 0}
          insertables={insertablesOn(data.objects, object)}
          readOnly={readOnly}
          problem={(path) => problem(`${caseAt(0)}.button.${path}`)}
          onChange={(more) => change(changedEvent(draft, step, happening.id, more))}
        />
      )}
      {step && happening?.by === "button" && (
        <Asking
          key={`${at} ${happening.id} asks`}
          asks={happening.asks}
          object={object}
          readOnly={readOnly}
          problem={(path) => problem(`${caseAt(0)}.button.${path}`)}
          onChange={(asks) => change(changedEvent(draft, step, happening.id, { asks }))}
        />
      )}
    </>
  );
  return (
    <>
      <Layout
        side={
          <ModuleSide structure={data.structure} modules={data.modules} module={module.key} />
        }
        path={`${pathname} ${JSON.stringify(subject)}`}
        grid={grid}
        wide={isDrawn}
      >
        <div className="building stack">
          {workflow && (
            <div className="row apart">
              <h2>{name}</h2>
              <Views view={view} onChange={setView} />
            </div>
          )}
          {refusal && unreachable && (
            <section role="alert" className="card stack tight">
              <h2>{texts.cannotSave}</h2>
              <p className="error">{messageOf(refusal)}</p>
              <p className="muted">{texts.outOfReachHelp}</p>
            </section>
          )}
          {workflow ? (
            <>
              {!isDrawn && settings}
              {isDrawn ? (
                <Schema
                  name={name}
                  draft={draft}
                  known={known}
                  subject={subject}
                  unsent={unsent}
                  nameOf={nameOf}
                  readOnly={readOnly}
                  onOpen={setSubject}
                  onMove={(places) => change({ ...draft, places })}
                  onLink={(from, to) => setLink({ from, to })}
                  onAdd={(place, places) => setSubject({ type: "new step", at: { place, places } })}
                  onRemoveStep={askRemoving}
                  onRemove={(from, exit) => {
                    change(withoutExit(draft, from, exit));
                    setSubject({ type: "step", step: from });
                  }}
                />
              ) : (
                <Diagram
                  draft={draft}
                  known={known}
                  subject={subject}
                  unsent={unsent}
                  textOf={textOf}
                  onOpen={setSubject}
                />
              )}
              {!readOnly && (
                <div className="row">
                  <Button onClick={() => setSubject({ type: "new step" })}>
                    <Icon name="plus" size={16} /> {texts.addStep}
                  </Button>
                  {isDrawn && <span className="muted">{texts.schema.drag}</span>}
                </div>
              )}
              {isDrawn && settings}
              {isDrawn && (
                <Missing
                  draft={draft}
                  known={known}
                  unsent={unsent}
                  nameOf={nameOf}
                  onOpen={setSubject}
                />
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
      <output className="visually-hidden" aria-live="assertive">
        {announced}
      </output>
      {linking && link && (
        <LinkDialog
          from={linking}
          to={link.to}
          nameOf={nameOf}
          choices={choicesAt(linking, link.to)}
          onLink={(asked) => {
            addLink(linking, link.to, asked);
            setLink(null);
          }}
          guards={{ guards: data.guards, trip: { object, back, from: name }, also }}
          onLeave={(path, { event, guard }) => {
            const { guarded, ...next } = guardedLink(linking, link.to, event!, guard!);
            const target = { step: linking.id, event: next.subject.event, case: guarded, which: "guard" } as const;
            toMake(path, target, next);
          }}
          onCreate={(name) => makeArrival(linking, name, link.to)}
          onClose={() => setLink(null)}
        />
      )}
      {question === "delete step" && step && (
        <Dialog title={texts.deleteStepSure(nameOf(step.id))} onClose={() => setQuestion(null)}>
          <p>{texts.deleteStepHelp}</p>
          <div className="row">
            <Button
              danger
              onClick={() => {
                setQuestion(null);
                removeStep(step);
              }}
            >
              {texts.deleteStep}
            </Button>
            <Button onClick={() => setQuestion(null)}>{t.common.cancel}</Button>
          </div>
        </Dialog>
      )}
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
      {asksDelete && (
        <Deletion
          name={name}
          what={ownName(deleting.names)}
          off={deleting.off}
          error={remove.error}
          busy={remove.isPending}
          onConfirm={() => remove.mutate()}
          onClose={() => {
            setAsksDelete(false);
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

/** Only its name. What leads there is set once it is in the diagram. */
function NewStep({
  draft,
  onAdd,
  onClose,
}: {
  draft: WorkflowDraft;
  onAdd: (draft: WorkflowDraft, added: number) => void;
  onClose: () => void;
}) {
  const texts = t.workflows;
  const { tenant } = useTenant();
  const [own] = languagesOf(tenant);
  const [labels, setLabels] = useState<Labels>({});
  const [asked, setAsked] = useState(false);
  const taken = draft.steps.map((step) => step.key);
  const key = keyOf(labels, taken, placeKeyFor);
  // The server says the same, but only when all of it is saved.
  const problems: Record<string, string> = {
    ...(!labels[own]?.trim() && { [LABELS + own]: t.reasons.required }),
    ...(!key && { [`${LABELS}en`]: t.reasons.required }),
  };
  const line = { group: "general", required: true } as const;
  return (
    <Grid
      subject="new step"
      title={texts.newStep}
      groups={[{ key: "general", label: t.objects.general, help: texts.newStepHelp }]}
      properties={[
        { ...line, key: LABELS + own, label: t.common.name, type: "text" },
        ...englishName(tenant, false, LABELS),
        { ...READ_ONLY, key: "key", label: t.objects.key, code: true, help: t.objects.keyHelp },
      ]}
      values={{
        ...nameValues(labels),
        key: key || null,
      }}
      errors={asked ? problems : {}}
      onChange={(property, value) => {
        setLabels(renamed(labels, property, value) ?? labels);
      }}
      onSubmit={() => {
        setAsked(true);
        if (Object.keys(problems).length > 0) return;
        const names = namesToSend(tenant, labels, LABELS);
        const step = { ...newStep(draft.steps), key, labels: names };
        onAdd({ ...draft, steps: [...draft.steps, step] }, step.id);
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
