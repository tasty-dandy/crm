/** Drawing an automation in « Modules »: what starts it, its boxes, and what leads from one to another. */
import { type ReactNode, useEffect, useRef, useState } from "react";
import { Navigate, useLocation, useParams, useSearchParams } from "react-router";
import type { Action } from "../../../api/types/Action.ts";
import type { Automation } from "../../../api/types/Automation.ts";
import type { AutomationDeed } from "../../../api/types/AutomationDeed.ts";
import type { AutomationInput } from "../../../api/types/AutomationInput.ts";
import type { AutomationUpdate } from "../../../api/types/AutomationUpdate.ts";
import type { OwnModule } from "../../../api/types/OwnModule.ts";
import type { ServiceOffer } from "../../../api/types/ServiceOffer.ts";
import type { WorkflowEvent } from "../../../api/types/WorkflowEvent.ts";
import { ApiError } from "../../../api/error.ts";
import { ORIGIN } from "../../../core/addresses.ts";
import { useOrigin } from "../../../core/origin.ts";
import { addressWith, forget, keep, kept, RESUMED } from "../../../core/stash.ts";
import { useTenant } from "../../../core/tenant.ts";
import { UnknownPage } from "../../../core/TenantShell.tsx";
import { t } from "../../../i18n/index.ts";
import { messageOf } from "../../../i18n/messages.ts";
import { named, ownName } from "../../../i18n/names.ts";
import type { Property, Value } from "../../../property-grid/index.ts";
import {
  Button,
  Dialog,
  LinkButton,
  LoadFailure,
  Loading,
  SaveButton,
  usePageTitle,
  useUnsavedChanges,
} from "../../../ui/controls.tsx";
import { type History, NOTHING, recorded } from "../../../ui/history.ts";
import { Icon } from "../../../ui/Icon.tsx";
import { useTyping } from "../../../ui/typing.ts";
import { useUndoing } from "../../../ui/useUndoing.ts";
import type { Known as Values } from "../../guards/definition.ts";
import { useKnown } from "../../guards/queries.ts";
import type { Returned } from "../../guards/roundTrip.ts";
import { objectKeyFor } from "../../schemas/keys.ts";
import { Deletion, Grid, LABELS, nameValues, newNameProperties, renamed, translations } from "../../schemas/objects/Grid.tsx";
import { Layout } from "../../schemas/objects/Layout.tsx";
import { objectsOf } from "../../schemas/objects/model.ts";
import { useModuleLock } from "../../schemas/objects/ModuleGrid.tsx";
import { ModuleSide } from "../../schemas/objects/ModuleSide.tsx";
import { keyOf, namesToSend } from "../../schemas/objects/naming.ts";
import { reachOf } from "../../schemas/objects/needs.ts";
import { pathToModule } from "../../schemas/objects/place.ts";
import { type Arrival, useDeleting } from "../../schemas/objects/scope.ts";
import { sorted } from "../../widgets/arrange/editor.ts";
import { Others } from "../../widgets/arrange/grids.tsx";
import { type Building, useBuilding } from "../../widgets/arrange/queries.ts";
import { MODULE } from "../../widgets/roundTrip.ts";
import { called, SEND } from "../actions.ts";
import { firstView, type View, Views } from "../Canvas.tsx";
import { newStart } from "../draft.ts";
import { textProperties } from "../grids.tsx";
import { guardSubjects } from "../origins.ts";
import { useWorkflowChange, useWorkflowEvents } from "../queries.ts";
import { sendablesOf } from "../sending.ts";
import { SentEvent } from "../SentEvent.tsx";
import { Starts } from "../Starts.tsx";
import type { Known } from "../words.ts";
import { AUTOMATIONS_PATH, automationPath, EVENT, OBJECT } from "./address.ts";
import { BoxGrid, NewBox } from "./BoxGrid.tsx";
import { BoxList, Remarks } from "./BoxList.tsx";
import { Chart } from "./Chart.tsx";
import {
  definitionOf,
  type Draft,
  draftOf,
  type GuardPlace,
  placeOf,
  startedBy,
  type Subject,
  withGuard,
} from "./draft.ts";
import { linked, newBox, type Outcome, startingAt, withoutBox } from "./graph.ts";
import { placesOf } from "./layout.ts";
import { addressOf, AUTOMATIONS, useAutomationActions, useAutomations, useItsOffers } from "./queries.ts";
import { startablesOf } from "./starting.ts";
import { type Names, placeText, startTexts } from "./words.ts";
import "../../widgets/build/build.css";
import "../workflows.css";
import "./automations.css";

export function NewAutomation() {
  const [params] = useSearchParams();
  return (
    <Frame>
      {(loaded) => {
        const module = loaded.data.modules.find(({ key }) => key === params.get(MODULE));
        if (!module) return <UnknownPage />;
        return <WithOffers key={module.key} {...loaded} module={module} automation={null} />;
      }}
    </Frame>
  );
}

export function EditAutomation() {
  const { id = "" } = useParams();
  const { path } = useTenant();
  const [round, setRound] = useState(0);
  return (
    <Frame>
      {({ again, ...loaded }) => {
        const automation = loaded.automations.find((one) => one.id === id);
        // Someone may have deleted it.
        if (!automation) return <Navigate to={path("objets")} replace />;
        const module = loaded.data.modules.find(({ key }) => key === automation.module);
        if (!module) return <UnknownPage />;
        return (
          <WithOffers
            key={`${id} ${round}`}
            {...loaded}
            module={module}
            automation={automation}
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
  automations: Automation[];
  events: WorkflowEvent[];
  values: Values;
  actions: Act[];
  again: () => Promise<unknown>;
}

type Act = Action<AutomationDeed>;

function Frame({ children }: { children: (loaded: Loaded) => ReactNode }) {
  const [building, automations, events] = [useBuilding(), useAutomations(), useWorkflowEvents()];
  const [values, actions] = [useKnown(), useAutomationActions()];
  const again = () =>
    Promise.all([
      building.refetch(),
      automations.refetch(),
      events.refetch(),
      values.refetch(),
      actions.refetch(),
    ]);
  if (!building.data || !automations.data || !events.data || !values.data || !actions.data) {
    const error =
      building.error ?? automations.error ?? events.error ?? values.error ?? actions.error;
    return error ? <LoadFailure error={error} retry={() => void again()} /> : <Loading />;
  }
  return children({
    data: building.data,
    automations: automations.data,
    events: events.data,
    values: values.data,
    actions: actions.data,
    again,
  });
}

interface EditingProps extends Omit<Loaded, "automations"> {
  module: OwnModule;
  /** `null` for a new one. */
  automation: Automation | null;
  offers: ServiceOffer[];
}

/** Its boxes are told by the names of their services. */
function WithOffers(props: Omit<EditingProps, "offers">) {
  const offers = useItsOffers(props.module.key);
  if (!offers.data) {
    return offers.error ? (
      <LoadFailure error={offers.error} retry={() => void offers.refetch()} />
    ) : (
      <Loading />
    );
  }
  return <Editing {...props} offers={offers.data} />;
}

/** What was there before a change, and what was chosen then. */
interface Moment {
  draft: Draft;
  object: string;
  subject: Subject;
}

/** What is kept while someone makes a guard. */
interface Kept {
  /** None when it was kept before there were any. */
  changes?: History<Moment>;
  /** The one that someone was looking at. */
  view: View;
  first: Draft;
  draft: Draft;
  version: number;
  object: string;
  subject: Subject;
  target: GuardPlace;
}

const stashOf = (id: string | null) => `automation.${id ?? "new"}`;
const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

function Editing({
  data,
  events: allEvents,
  values,
  actions: deeds,
  module,
  automation,
  offers,
  again,
}: EditingProps) {
  const texts = t.automations;
  const { tenant, path, can } = useTenant();
  // As for a workflow.
  const reads = can("schemas.write");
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
    params.has(RESUMED) ? kept<Kept>(tenant.id, stashOf(automation?.id ?? null)) : null,
  );
  const [first, setFirst] = useState(
    () => resumed?.first ?? (automation ? draftOf(automation) : startedBy(params.get(EVENT))),
  );
  const [draft, setDraft] = useState(() => {
    if (!resumed) return first;
    const guard = (state as Returned | null)?.guard;
    return guard ? withGuard(resumed.draft, resumed.target, guard) : resumed.draft;
  });
  const [version, setVersion] = useState(resumed?.version ?? automation?.version ?? 0);
  const [object, setObject] = useState(
    resumed?.object ??
      automation?.object ??
      possible.find((one) => one.object === params.get(OBJECT))?.object ??
      (possible.find(({ block }) => block === module.key) ?? possible[0])?.object ??
      "",
  );
  const [subject, setSubject] = useState<Subject>(resumed?.subject ?? { type: "automation" });
  const [view, setView] = useState<View>(() => resumed?.view ?? firstView());
  const [announced, setAnnounced] = useState("");
  const [question, setQuestion] = useState<"conflict" | null>(null);
  const [asksDelete, setAsksDelete] = useDeleting();
  const [done, setDone] = useState((state as Arrival | null)?.notice ?? null);
  const changed = !same(draft, first);
  const toSave = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(changed, toSave);
  const key = automation?.key ?? keyOf(draft.labels, [], objectKeyFor);
  const name = named(draft.labels) || texts.create;
  usePageTitle(name);

  // This one is only taken back once.
  useEffect(() => {
    if (!resumed) return;
    const query = new URLSearchParams(location.search);
    query.delete(RESUMED);
    history.replaceState({ ...history.state, usr: null }, "", addressWith(location.pathname, query));
    forget(tenant.id, stashOf(automation?.id ?? null));
  }, [resumed, tenant.id, automation?.id]);

  const { boxes } = draft;
  const table = objects.find((one) => one.object === object);
  const known: Known = { events: allEvents, guards: data.guards, values, objects: data.objects };
  const sendable = sendablesOf(allEvents);
  const startable = startablesOf(useAutomations().data ?? [], data.modules);
  const names: Names = { boxes, offers, sendable, startable, objects: data.objects, modules: data.modules };
  const events = allEvents.filter(
    ({ about, of, module: by }) =>
      by !== null
        ? // Those of the company are sent from any record.
          reach.includes(by)
        : about.includes(object) &&
          reach.includes(objects.find((one) => one.object === of)?.block ?? ""),
  );

  const [adding, changing, deleting] = (["add", "change", "delete"] as const).map(
    (key) => deeds.find((one) => one.key === key)!,
  ) as [Act, Act, Act];
  const { sends, keeps } = useTyping(draft, setDraft, setFirst);
  const save = useWorkflowChange<void, Automation>(
    ({ perform }) => {
      sends(draft);
      const { labels, places } = draft;
      const definition = definitionOf(draft);
      if (automation) {
        const update: AutomationUpdate = { version, labels, definition, places };
        return perform(changing, "PUT", addressOf(automation), update);
      }
      const input: AutomationInput = {
        key,
        labels: namesToSend(tenant, labels, LABELS),
        object,
        definition,
        places,
      };
      return perform(adding, "POST", `${AUTOMATIONS}/${module.key}`, input);
    },
    {
      onSaved: () => {
        if (!automation) unsaved.release();
      },
      onDone: (saved) => {
        if (!automation) {
          const arrival: Arrival = { notice: texts.created };
          return unsaved.leave(path(automationPath(saved.id)), { replace: true, state: arrival });
        }
        setVersion(saved.version);
        undoing.forget();
        setDone(keeps(draftOf(saved)) ? texts.saved : null);
      },
    },
  );
  const remove = useWorkflowChange<void>(
    ({ perform }) => perform(deleting, "DELETE", addressOf(automation!)),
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
        if (reason?.reason === "automation_changed") return setQuestion("conflict");
        // It is about what is not there any more: whoever goes on stays where they are.
        if (touched.current) return save.reset();
        // Shows where it is.
        const place = placeOf(field, boxes);
        setSubject(place ? { type: "box", ...place } : { type: "automation" });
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
      setSubject(moment.subject.type === "new box" ? { type: "automation" } : moment.subject);
      setDone(null);
      if (save.error) save.reset();
      setAnnounced(way === "undo" ? t.arrange.undone : t.arrange.redone);
    },
    onNothing: (way) =>
      setAnnounced(way === "undo" ? t.arrange.nothingToUndo : t.arrange.nothingToRedo),
    isBusy: save.isPending,
    isOff: readOnly,
    isApart: subject.type === "new box",
  });
  const change = (more: Partial<Draft>) => {
    undoing.remember();
    touched.current = true;
    setDraft({ ...draft, ...more });
    setDone(null);
    if (save.error) save.reset();
  };

  const refusal = question === null && save.error instanceof ApiError ? save.error : null;
  const refused = placeOf(refusal?.field, boxes);
  const problem = (field: string) => (refusal?.field === field ? messageOf(refusal) : null);

  const query = new URLSearchParams(
    automation ? {} : { [MODULE]: module.key, ...(origin && { [ORIGIN]: origin }) },
  );
  query.set(RESUMED, "1");
  const back = addressWith(
    automation ? automationPath(automation.id) : `${AUTOMATIONS_PATH}/nouveau`,
    query,
  );
  const toGuard = (to: string, target: GuardPlace) => {
    const stash: Kept = { first, draft, version, object, subject, target, view, changes: undoing.changes };
    keep(tenant.id, stashOf(automation?.id ?? null), stash);
    // For whoever comes back with the button of the browser.
    history.replaceState(history.state, "", addressWith(location.pathname, query));
    unsaved.release();
    unsaved.leave(path(to));
  };

  const box = subject.type === "box" ? boxes.find((one) => one.key === subject.box) : undefined;
  const common = {
    form: toSave,
    lock: lock?.why,
    done,
    ...(!readOnly && { onSubmit: send }),
  };
  /** The buttons under any part of it: all of it is saved together. */
  const footer = (others: string[], more: ReactNode) =>
    lock ? (
      lock.action
    ) : (
      <>
        <Others texts={others} />
        {automation ? (
          <SaveButton changed={changed} busy={save.isPending} />
        ) : (
          <Button type="submit" primary busy={save.isPending}>
            {ownName(adding.names)}
          </Button>
        )}
        {more}
      </>
    );
  const told = (properties: Property[]) => {
    const found = sorted(
      save.error && question === null ? { [refusal?.field ?? ""]: messageOf(save.error) } : {},
      properties,
    );
    // Those are told in the middle.
    const elsewhere = refused !== null || refusal?.field?.startsWith("definition.starts");
    return elsewhere ? { ...found, others: [] } : found;
  };

  function add(service: string, after: { box: string; outcome: Outcome } | null) {
    const added = newBox(boxes, called(service, object));
    const next = [...boxes, added];
    const all = after ? linked(next, after.box, after.outcome, added.key) : next;
    // Once someone arranged them, those that are there stay where they are seen.
    const arranged = Object.keys(draft.places).length > 0;
    change({
      boxes: all,
      ...(arranged && { places: placesOf(all, placesOf(boxes, draft.places)) }),
    });
    setSubject({ type: "box", box: added.key, outcome: null });
  }

  function grid(): ReactNode {
    if (subject.type === "new box" && !readOnly) {
      return (
        <NewBox
          names={names}
          module={module.key}
          onAdd={add}
          onClose={() => setSubject({ type: "automation" })}
        />
      );
    }
    if (!box) return automationGrid();
    return (
      <BoxGrid
        // What is typed belongs to these fields.
        key={`${undoing.turns} ${box.key} ${JSON.stringify(box.context)}`}
        common={common}
        names={names}
        box={box}
        module={module.key}
        object={object}
        starts={draft.starts}
        events={allEvents}
        possible={possible.map((one) => one.object)}
        sendable={sendablesOf(events)}
        startable={startable.filter((one) => reach.includes(one.module))}
        guards={{
          guards: data.guards,
          back,
          from: name,
          also: guardSubjects(draft.starts, allEvents, data.objects, object),
        }}
        readOnly={readOnly}
        told={told}
        problem={problem}
        onChange={(boxes) => change({ boxes })}
        onLeave={(to, field, rank) => toGuard(to, { box: box.key, field, rank })}
        footer={(others) =>
          footer(
            others,
            <>
              <Button onClick={() => setSubject({ type: "automation" })}>{texts.backToAll}</Button>
              {boxes[0] !== box && (
                <Button onClick={() => change({ boxes: startingAt(boxes, box.key) })}>
                  {texts.startHere}
                </Button>
              )}
              <Button
                onClick={() => {
                  change({ boxes: withoutBox(boxes, box.key) });
                  setSubject({ type: "automation" });
                }}
              >
                {texts.removeBox}
              </Button>
            </>,
          )
        }
      />
    );
  }

  function automationGrid() {
    const isFixed = automation !== null || boxes.length > 0;
    const aboutHelp = () => {
      if (possible.length === 0) return t.workflows.noObject;
      if (automation) return "";
      return isFixed ? texts.aboutKept : texts.aboutHelp;
    };
    const properties: Property[] = [
      ...(automation
        ? textProperties(tenant, readOnly, LABELS, t.common.name)
        : newNameProperties(tenant, readOnly)),
      {
        key: "key",
        label: t.objects.key,
        group: "general",
        type: "text",
        code: true,
        readOnly: true,
        ...(!automation && { help: t.objects.keyHelp }),
      },
      {
        key: "object",
        label: texts.about,
        group: "general",
        type: "choice",
        required: true,
        readOnly: readOnly || isFixed,
        help: aboutHelp(),
        choices: (automation && table ? [table] : possible).map((one) => ({
          value: one.object,
          label: ownName(one.one),
        })),
      },
    ];
    const { placed, others } = told(properties);
    return (
      <Grid
        {...common}
        subject="automation"
        making={!automation}
        kind={texts.kind(named(module.labels))}
        title={name}
        groups={[{ key: "general", label: t.objects.general }, ...translations(tenant)]}
        properties={properties}
        values={{ ...nameValues(draft.labels), key: key || null, object: object || null }}
        errors={placed}
        onChange={(property: string, value: Value) => {
          const labels = renamed(draft.labels, property, value);
          if (labels) return change({ labels });
          if (property === "object") {
            setObject(String(value ?? ""));
            // The events and the guards are about the other one.
            return change({ starts: [newStart([])] });
          }
        }}
        footer={footer(
          others,
          automation ? (
            <Button danger onClick={() => setAsksDelete(true)}>{ownName(deleting.names)}</Button>
          ) : (
            <LinkButton to={path(origin ?? pathToModule(module.key))}>{t.common.cancel}</LinkButton>
          ),
        )}
      />
    );
  }

  const shown = {
    names,
    start: startTexts(known, draft.starts),
    subject,
    refused,
    onOpen: setSubject,
  };
  // With a single box, there is nothing to draw.
  const several = boxes.length > 1;
  const drawn = several && view === "chart";
  return (
    <>
      <Layout
        side={<ModuleSide structure={data.structure} modules={data.modules} module={module.key} />}
        path={`${pathname} ${JSON.stringify(subject)}`}
        grid={grid}
        wide
      >
        <div className="building stack tight">
          <div className="row apart">
            <h2>{name}</h2>
            {several && <Views view={view} onChange={setView} />}
          </div>
          {refusal && refused && (
            <section role="alert" className="card failed stack tight">
              <h2>{texts.cannotSave}</h2>
              <p>
                <strong>{placeText(names, refused)}</strong>
                <br />
                {messageOf(refusal)}
              </p>
            </section>
          )}
          {subject.type === "automation" && !readOnly && (
            <Starts
              starts={draft.starts}
              events={events}
              object={object}
              objects={data.objects}
              values={values}
              guards={data.guards}
              trip={{ object, back, from: name }}
              help={draft.starts.length === 0 ? texts.noStart : texts.startsHelp}
              optional
              problem={problem}
              onChange={(starts) => change({ starts })}
              onLeave={(to, start) => toGuard(to, { start })}
            />
          )}
          {readOnly && draft.starts.length === 0 && <p className="muted">{texts.noStart}</p>}
          {boxes.length === 0 && <p className="card muted">{texts.nothing}</p>}
          {boxes.length > 0 && !drawn && <BoxList {...shown} />}
          {drawn && (
            <Chart
              {...shown}
              name={name}
              places={draft.places}
              readOnly={readOnly}
              onMove={(places) => change({ places })}
              onLink={(from, outcome, to) => {
                change({ boxes: linked(boxes, from, outcome, to) });
                setSubject({ type: "box", box: from, outcome });
              }}
            />
          )}
          {box?.service === SEND && box.context.event && reads && (
            <SentEvent
              target={box.context.event}
              changed={{
                object: "automation",
                id: automation?.id ?? "",
                labels: draft.labels,
                definition: { starts: definitionOf(draft).starts, steps: [] },
              }}
            />
          )}
          {!readOnly && (
            <div className="row">
              <Button onClick={() => setSubject({ type: "new box" })}>
                <Icon name="plus" size={16} /> {texts.addBox}
              </Button>
              {drawn && <span className="muted">{texts.dragHelp}</span>}
            </div>
          )}
          {drawn && <Remarks names={names} onOpen={setSubject} />}
        </div>
      </Layout>
      <output className="visually-hidden" aria-live="assertive">
        {announced}
      </output>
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
