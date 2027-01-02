/** A workflow as boxes and arrows: a box for each step, an arrow for each place where something
 * leads. */
import {
  BaseEdge,
  type Edge,
  EdgeLabelRenderer,
  type EdgeProps,
  Handle,
  MarkerType,
  type Node,
  type NodeProps,
  Position,
  useConnection,
} from "@xyflow/react";
import { createContext, useCallback, useContext, useEffect } from "react";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { type Asked, Canvas, type Drawn, type Offer, sized, useSteps } from "./Canvas.tsx";
import {
  aloneIn,
  type DraftEvent,
  type DraftStep,
  type Exit,
  expires,
  MOMENTS,
  type Subject,
  type WorkflowDraft,
} from "./draft.ts";
import { anchored, HEIGHT, type Places, WIDTH } from "./drawing.ts";
import { type Arrow, LABEL_WIDTH, pathOf, schemaOf, START, type Tie } from "./schema.ts";
import { caseText, happensText, type Known, startText } from "./words.ts";

interface SharedProps {
  subject: Subject;
  readOnly: boolean;
  onOpen: (subject: Subject) => void;
  /** `step`: where the arrow leaves. */
  onRemove: (step: number, exit: Exit) => void;
  /** Asks first. The first one always stays. */
  onRemoveStep: (step: number) => void;
}

interface SchemaProps extends SharedProps {
  name: string;
  draft: WorkflowDraft;
  known: Known;
  /** Names of the events that nothing sends yet. */
  unsent: Set<string>;
  nameOf: (step: number | null) => string;
  onMove: (places: Places) => void;
  /** `places`: of all the boxes, as they are seen, and of the new one. */
  onAdd: (place: Places[string], places: Places) => void;
  /** Ids of the steps. */
  onLink: (from: number, to: number) => void;
}

/** An arrow with what it opens, and what it says to whoever does not see it. */
interface Way extends Tie {
  step: number;
  exit: Exit;
  opens: Subject;
  says: string;
  isExpiration: boolean;
  isUnsent: boolean;
}

type StepNode = Node<{ id: number; name: string; does: string; isAlone: boolean; isFirst: boolean }, "step">;
type StartNode = Node<{ starts: string[] }, "start">;
type WayEdge = Edge<{ arrow: Arrow; way: Way | undefined; chosen: boolean }, "way">;

const Shared = createContext<SharedProps | null>(null);

/** The key « Suppr » of a Mac is the second one. */
const isDeleting = (event: { key: string; repeat: boolean }) =>
  !event.repeat && ["Delete", "Backspace"].includes(event.key);

const SIDES = [Position.Top, Position.Right, Position.Bottom, Position.Left];

/** « 2 en entrant, 1 pendant l'étape ». */
const doesText = ({ actions, fields }: DraftStep) =>
  [
    ...(fields.length > 0 ? [t.workflows.fieldCount(fields.length)] : []),
    ...MOMENTS.filter((moment) => actions[moment].length > 0).map((moment) =>
      t.workflows.schema.does[moment](actions[moment].length),
    ),
  ].join(" · ");

/** A name is enough for a button: it is what people read. */
const shortText = (known: Known, event: DraftEvent) =>
  event.by === "button" ? named(event.button) || t.workflows.unnamed : happensText(known, event);

/** Each case that leads somewhere, in the order where they are tried, then the expiration. */
function waysOf({ steps }: WorkflowDraft, known: Known, unsent: Set<string>, nameOf: SchemaProps["nameOf"]): Way[] {
  const texts = t.workflows;
  const keyOf = (id: number | null) => steps.find((step) => step.id === id)?.key;
  return steps.flatMap((step) => [
    ...step.events.flatMap((event) =>
      event.cases.flatMap((one): Way[] => {
        const to = keyOf(one.to);
        if (to === undefined) return [];
        const when = caseText(known, event, one);
        return [
          {
            key: `${step.key}.${event.id}.${one.id}`,
            from: step.key,
            to,
            lines: [shortText(known, event), ...(when === texts.cases.always ? [] : [when])],
            step: step.id,
            exit: { event: event.id, case: one.id },
            opens: { type: "event", step: step.id, event: event.id },
            says: texts.schema.arrow(
              nameOf(step.id),
              `${happensText(known, event)}, ${when}`,
              nameOf(one.to),
            ),
            isExpiration: false,
            isUnsent: unsent.has(event.event),
          },
        ];
      }),
    ),
    ...(expires(step) && keyOf(step.expiration.to) !== undefined
      ? [
          {
            key: `${step.key}.expiration`,
            from: step.key,
            to: keyOf(step.expiration.to)!,
            lines: [texts.expiration.badge(step.expiration.amount!, step.expiration.unit)],
            step: step.id,
            exit: "expiration" as const,
            opens: { type: "expiration", step: step.id } satisfies Subject,
            says: texts.schema.arrow(
              nameOf(step.id),
              texts.expiration.badge(step.expiration.amount!, step.expiration.unit),
              nameOf(step.expiration.to),
            ),
            isExpiration: true,
            isUnsent: false,
          },
        ]
      : []),
  ]);
}

/** The heads of the arrows are drawn apart from them: they do not follow the style sheet. */
const BLUE = "#2350c9";
const ORANGE = "#e08a00";

export function Schema({ name, draft, known, unsent, nameOf, onMove, onAdd, onLink, ...shared }: SchemaProps) {
  const { subject, readOnly } = shared;
  const texts = t.workflows.schema;
  const { steps, starts } = draft;
  const chosen = "step" in subject ? steps.find(({ id }) => id === subject.step)?.key : undefined;
  // The set is another one each time: only what is in it matters.
  const silent = [...unsent].join();
  const draw = useCallback(
    (places: Places): Drawn => {
      const ways = new Map(waysOf(draft, known, unsent, nameOf).map((way) => [way.key, way]));
      const alone = aloneIn(draft);
      const drawing = schemaOf(steps.map(({ key }) => key), [...ways.values()], places);
      return {
        boxes: drawing.boxes,
        around: drawing.around,
        nodes: [
          ...(drawing.start
            ? [
                {
                  id: START,
                  type: "start",
                  position: drawing.start,
                  ...sized(WIDTH, HEIGHT),
                  draggable: false,
                  data: { starts: starts.map((start) => startText(known, start)) },
                },
              ]
            : []),
          ...steps.map((step) => ({
            id: step.key,
            type: "step",
            position: drawing.boxes[step.key]!,
            ...sized(WIDTH, HEIGHT),
            draggable: !readOnly,
            data: {
              id: step.id,
              name: nameOf(step.id),
              does: doesText(step),
              isAlone: alone.has(step.id),
              isFirst: step === steps[0],
            },
          })),
        ],
        edges: drawing.arrows.map((arrow) => {
          const way = ways.get(arrow.key);
          const isChosen =
            way !== undefined &&
            "step" in subject &&
            way.step === subject.step &&
            (way.exit === "expiration"
              ? subject.type === "expiration"
              : subject.type === "event" && way.exit.event === subject.event);
          return {
            id: arrow.key,
            type: "way",
            source: arrow.from,
            target: arrow.to,
            focusable: false,
            selectable: false,
            // Above the others.
            zIndex: isChosen ? 1 : 0,
            markerEnd: {
              type: MarkerType.ArrowClosed,
              width: 18,
              height: 18,
              color: isChosen ? ORANGE : BLUE,
            },
            data: { arrow, way, chosen: isChosen },
          };
        }),
      };
    },
    // oxlint-disable-next-line react/exhaustive-deps -- the names come from these
    [draft, readOnly, subject, known.events, known.guards, silent],
  );
  const { onRemoveStep } = shared;
  const removable =
    !readOnly && subject.type === "step" && subject.step !== steps[0]!.id ? subject.step : null;
  // The one that is chosen, when nothing has the focus: after a click on the background.
  useEffect(() => {
    if (removable === null) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.target !== document.body || !isDeleting(event)) return;
      event.preventDefault();
      onRemoveStep(removable);
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [removable, onRemoveStep]);

  function menuOf({ box, place, boxes }: Asked): Offer | null {
    if (readOnly) return null;
    const words = t.workflows;
    if (box === null) {
      // The box comes around the pointer.
      const at = anchored({ x: place.x - WIDTH / 2, y: place.y - HEIGHT / 2 });
      const add = { key: "add", label: words.addStep, icon: "plus", onSelect: () => onAdd(at, boxes) } as const;
      return { title: name, items: [add] };
    }
    const step = steps.find(({ key }) => key === box);
    if (!step) return null;
    const isFirst = step === steps[0];
    return {
      title: nameOf(step.id),
      items: [
        {
          key: "delete",
          label: words.deleteStep,
          icon: "trash",
          danger: true,
          disabled: isFirst,
          onSelect: () => onRemoveStep(step.id),
        },
      ],
      ...(isFirst && { note: words.firstStays }),
    };
  }

  return (
    <Shared value={shared}>
      <Canvas
        label={texts.of(name)}
        help={texts.help}
        tidy={texts.tidy}
        places={draft.places}
        draw={draw}
        chosen={chosen ?? null}
        readOnly={readOnly}
        nodeTypes={NODES}
        edgeTypes={EDGES}
        // All of the box receives an arrow, and nothing around it does.
        reach={1}
        onMove={onMove}
        menuOf={menuOf}
        onLink={(from, _, to) => {
          const idOf = (key: string) => steps.find((step) => step.key === key)!.id;
          onLink(idOf(from), idOf(to));
        }}
      />
    </Shared>
  );
}

function StepShape({ id: key, data: { id, name, does, isAlone, isFirst } }: NodeProps<StepNode>) {
  const { subject, readOnly, onOpen, onRemoveStep } = useContext(Shared)!;
  const { onKeyDown, ...steps } = useSteps(key);
  const isLinking = useConnection((connection) => connection.inProgress);
  const isHere = "step" in subject && subject.step === id;
  const detail = isAlone ? t.workflows.schema.alone : does;
  return (
    <>
      <button
        type="button"
        className={`chart-box nopan${isHere ? " here" : ""}${isAlone ? " alone" : ""}`}
        title={[name, isAlone ? t.workflows.alone : does].filter(Boolean).join("\n")}
        aria-label={[name, detail].filter(Boolean).join(", ")}
        aria-pressed={isHere && subject.type !== "event" && subject.type !== "expiration"}
        onClick={() => onOpen({ type: "step", step: id })}
        {...steps}
        aria-keyshortcuts={readOnly || isFirst ? undefined : "Delete"}
        onKeyDown={(event) => {
          if (readOnly || isFirst || !isDeleting(event)) return onKeyDown?.(event);
          event.preventDefault();
          onRemoveStep(id);
        }}
      >
        <strong>{name}</strong>
        {detail && <span>{detail}</span>}
      </button>
      <Handle
        id="in"
        type="target"
        position={Position.Left}
        className={`schema-in${isLinking ? " linking" : ""}`}
        isConnectableStart={false}
      />
      {SIDES.map((side) => (
        <Handle
          key={side}
          id={side}
          type="source"
          position={side}
          className={`schema-dot${isHere ? " shown" : ""}`}
          isConnectable={!readOnly}
        />
      ))}
    </>
  );
}

function StartShape({ data: { starts } }: NodeProps<StartNode>) {
  const { subject, onOpen } = useContext(Shared)!;
  const [first, ...others] = starts.map((start) => t.workflows.start(start));
  return (
    <>
      <button
        type="button"
        className="chart-box chart-start nopan"
        title={[first, ...others].join("\n")}
        aria-pressed={subject.type === "workflow"}
        onClick={() => onOpen({ type: "workflow" })}
      >
        <strong>{first}</strong>
        {others.length > 0 && <span>{t.automations.others(others.length)}</span>}
      </button>
      <Handle type="source" position={Position.Bottom} className="schema-in" isConnectable={false} />
    </>
  );
}

function WayShape({ id, data, markerEnd }: EdgeProps<WayEdge>) {
  const { readOnly, onOpen, onRemove } = useContext(Shared)!;
  const { arrow, way, chosen } = data!;
  const texts = t.workflows.schema;
  const remove = (from: HTMLElement) => {
    // The arrow is gone with what had the focus: it goes to the step that it left.
    from
      .closest(".chart")
      ?.querySelector<HTMLElement>(`[data-id="${CSS.escape(arrow.from)}"] .chart-box`)
      ?.focus({ preventScroll: true });
    onRemove(way!.step, way!.exit);
  };
  const look = `${chosen ? " chosen" : ""}${way?.isExpiration ? " expires" : ""}`;
  const { x, y } = arrow.label;
  return (
    <>
      <BaseEdge
        id={id}
        path={pathOf(arrow.points)}
        {...(markerEnd && { markerEnd })}
        className={`chart-line schema-line${look}`}
      />
      {way && (
        <EdgeLabelRenderer>
          <div
            className="schema-tag nopan nodrag"
            style={{
              // Over its own arrow, that goes above the others once it is chosen.
              zIndex: chosen ? 2 : undefined,
              transform: `translate(-50%, -50%) translate(${x}px, ${y}px)`,
            }}
          >
            <button
              type="button"
              className={`chart-label schema-label${look}${way.isUnsent ? " unsent" : ""}`}
              style={{ maxWidth: LABEL_WIDTH }}
              title={way.lines.join("\n")}
              aria-label={way.says}
              aria-pressed={chosen}
              aria-keyshortcuts={readOnly ? undefined : "Delete"}
              onClick={() => onOpen(way.opens)}
              onKeyDown={(event) => {
                if (readOnly || !isDeleting(event)) return;
                event.preventDefault();
                remove(event.currentTarget);
              }}
            >
              {way.lines.map((line) => (
                <span key={line}>{line}</span>
              ))}
            </button>
            {chosen && !readOnly && (
              <button
                type="button"
                className="schema-remove"
                title={texts.removeHelp}
                aria-label={texts.remove(way.says)}
                onClick={(event) => remove(event.currentTarget)}
              >
                <span aria-hidden="true">×</span>
              </button>
            )}
          </div>
        </EdgeLabelRenderer>
      )}
    </>
  );
}

const NODES = { step: StepShape, start: StartShape };
const EDGES = { way: WayShape };

/** What is not on the schema, and keeps the workflow from being saved or from working. */
export function Missing({
  draft,
  known,
  unsent,
  nameOf,
  onOpen,
}: Pick<SchemaProps, "draft" | "known" | "unsent" | "nameOf" | "onOpen">) {
  const texts = t.workflows;
  const all = draft.steps.flatMap((step) => [
    ...step.events.flatMap((event) => {
      const opens: Subject = { type: "event", step: step.id, event: event.id };
      const what = `${nameOf(step.id)}, ${happensText(known, event)}`;
      const isLost = event.cases.length === 0 || event.cases.some(({ to }) => to === null);
      return [
        ...(isLost ? [{ key: `${step.key}.${event.id}`, opens, what, why: texts.nowhere }] : []),
        ...(unsent.has(event.event)
          ? [{ key: `${step.key}.${event.id} unsent`, opens, what, why: texts.arriving.unsentShort }]
          : []),
      ];
    }),
    ...(expires(step) && step.expiration.to === null
      ? [
          {
            key: `${step.key}.expiration`,
            opens: { type: "expiration", step: step.id } satisfies Subject,
            what: `${nameOf(step.id)}, ${texts.expiration.line}`,
            why: texts.nowhere,
          },
        ]
      : []),
  ]);
  if (all.length === 0) return null;
  return (
    <section className="card stack tight" aria-label={texts.schema.missing}>
      <h2>{texts.schema.missing}</h2>
      <ul className="chart-remarks">
        {all.map(({ key, opens, what, why }) => (
          <li key={key}>
            <button type="button" className="chart-way" onClick={() => onOpen(opens)}>
              {what}
            </button>
            <span className="chart-warning">{why}</span>
          </li>
        ))}
      </ul>
    </section>
  );
}
