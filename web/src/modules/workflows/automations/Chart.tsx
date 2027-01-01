/** An automation as boxes and arrows, to look at, to choose from, to link and to arrange. */
import {
  Background,
  BaseEdge,
  ConnectionMode,
  type Edge,
  EdgeLabelRenderer,
  type EdgeProps,
  getSmoothStepPath,
  Handle,
  MarkerType,
  type Node,
  type NodeProps,
  Position,
  ReactFlow,
  ReactFlowProvider,
  useReactFlow,
  useViewportStore,
} from "@xyflow/react";
import { createContext, type KeyboardEvent, useContext, useEffect, useMemo, useRef, useState } from "react";
import type { AutomationBox } from "../../../api/types/AutomationBox.ts";
import { Zoom } from "../../../diagram/index.ts";
import { culture, t } from "../../../i18n/index.ts";
import type { Spot, Subject } from "./draft.ts";
import { type Outcome, OUTCOMES } from "./graph.ts";
import {
  anchored,
  type Arrow,
  drawingOf,
  END_HEIGHT,
  END_WIDTH,
  GRID,
  HEIGHT,
  type Places,
  type Side,
  WIDTH,
} from "./layout.ts";
import { boxText, detailText, type Names, outcomeText, serviceName, wayText } from "./words.ts";
import "@xyflow/react/dist/base.css";
import "../../../diagram/diagram.css";

interface ChartProps {
  name: string;
  names: Names;
  places: Places;
  /** « Quand : … », then on which condition. */
  start: [string, string];
  subject: Subject;
  /** What the server refuses. */
  refused: Spot | null;
  readOnly: boolean;
  onOpen: (subject: Subject) => void;
  onMove: (places: Places) => void;
  onLink: (from: string, outcome: Outcome, to: string) => void;
}

const POSITIONS: Record<Side, Position> = {
  left: Position.Left,
  right: Position.Right,
  top: Position.Top,
  bottom: Position.Bottom,
};
const START = "·start";
/** Id of the text telling how to use it with the keyboard. */
const HELP = "automation-help";
/** In pixels. Below, the hand only shook during a click. */
const MOVED = 4;
const AROUND = { top: "32px", right: "32px", bottom: "72px", left: "32px" } as const;

type BoxNode = Node<{ box: AutomationBox }, "box">;
type StartNode = Node<{ start: [string, string] }, "start">;
type EndNode = Node<Record<string, never>, "end">;
type ArrowEdge = Edge<{ arrow: Arrow }, "arrow">;

interface SharedProps extends Omit<ChartProps, "name" | "start" | "onLink" | "onMove" | "places"> {
  onStep: (box: string, x: number, y: number) => void;
}
const Shared = createContext<SharedProps | null>(null);

export function Chart(props: ChartProps) {
  return (
    <ReactFlowProvider>
      <Canvas {...props} />
    </ReactFlowProvider>
  );
}

function Canvas({ name, places, start, onMove, onLink, ...shared }: ChartProps) {
  const { names, subject, readOnly } = shared;
  const texts = t.automations;
  const flow = useReactFlow();
  const frame = useRef<HTMLElement>(null);
  const width = useViewportStore((state) => state.width);
  const height = useViewportStore((state) => state.height);
  /** Where the one being dragged is, until it is let go. */
  const [dragged, setDragged] = useState<Places>({});
  const drawing = useMemo(
    () => drawingOf(names.boxes, { ...places, ...dragged }),
    [names.boxes, places, dragged],
  );
  const chosen = subject.type === "box" ? subject.box : null;

  const nodes = useMemo((): (BoxNode | StartNode | EndNode)[] => {
    const sized = (width: number, height: number) => ({
      width,
      height,
      // Without it, the arrows are lost each time a box moves.
      measured: { width, height },
    });
    return [
      ...(drawing.start
        ? [
            {
              id: START,
              type: "start" as const,
              position: drawing.start,
              ...sized(WIDTH, HEIGHT),
              draggable: false,
              data: { start },
            },
          ]
        : []),
      ...names.boxes.map((box) => ({
        id: box.key,
        type: "box" as const,
        position: drawing.boxes[box.key]!,
        ...sized(WIDTH, HEIGHT),
        draggable: !readOnly,
        data: { box },
      })),
      ...Object.entries(drawing.ends).map(([key, position]) => ({
        id: key,
        type: "end" as const,
        position,
        ...sized(END_WIDTH, END_HEIGHT),
        draggable: false,
        data: {},
      })),
    ];
  }, [drawing, names.boxes, readOnly, start]);

  const edges = useMemo(
    () =>
      drawing.arrows.map((arrow): ArrowEdge => ({
        id: arrow.key,
        type: "arrow",
        source: arrow.box ?? START,
        sourceHandle: arrow.outcome ?? "out",
        target: arrow.to,
        targetHandle: "in",
        focusable: false,
        selectable: false,
        markerEnd: { type: MarkerType.ArrowClosed, width: 18, height: 18, ...colorOf(arrow, shared.refused) },
        data: { arrow },
      })),
    [drawing.arrows, shared.refused],
  );

  /** What is chosen elsewhere, or reached with the keyboard, may be out of sight. */
  function reveal(element: Element) {
    const [around, place] = [frame.current!.getBoundingClientRect(), element.getBoundingClientRect()];
    const shift = (start: number, end: number, from: number, to: number) =>
      start < from ? from - start : end > to ? to - end : 0;
    const x = shift(place.left, place.right, around.left + 16, around.right - 16);
    const y = shift(place.top, place.bottom, around.top + 16, around.bottom - 56);
    if (!x && !y) return;
    const now = flow.getViewport();
    void flow.setViewport({ ...now, x: now.x + x, y: now.y + y });
  }
  // All of it when it opens, and again when a box comes or goes. Otherwise, the place chosen by
  // whoever looks at it is kept.
  const fit = () => flow.fitView({ padding: AROUND, maxZoom: 1, minZoom: 0.6 });
  const count = names.boxes.length;
  const seen = useRef("");
  useEffect(() => {
    if (!width || !height) return;
    const look = () => {
      const element = frame.current?.querySelector(".chart-box[aria-pressed='true']");
      if (element) reveal(element);
    };
    const now = `${count} ${width} ${height}`;
    const isSame = seen.current === now;
    seen.current = now;
    const wait = requestAnimationFrame(() => void (isSame ? look() : fit().then(look)));
    return () => cancelAnimationFrame(wait);
    // oxlint-disable-next-line react/exhaustive-deps -- only when one of these changes
  }, [chosen, count, width, height]);

  /** Everything stays where it is seen, once something was moved. */
  const settle = (moved: Places) => onMove({ ...drawing.boxes, ...moved });
  const all = useMemo(
    () => ({
      ...shared,
      onStep: (box: string, x: number, y: number) => {
        const place = drawing.boxes[box]!;
        settle({ [box]: anchored({ x: place.x + x * GRID, y: place.y + y * GRID }) });
      },
    }),
    // oxlint-disable-next-line react/exhaustive-deps -- made again with each change of the page
    [shared, drawing],
  );
  return (
    <Shared value={all}>
      {/* Only watches where the focus is. */}
      {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions */}
      <section
        ref={frame}
        className="dg chart"
        aria-label={texts.chartOf(name)}
        onFocus={({ target }) => {
          if (target.closest(".react-flow__viewport") && target.matches(":focus-visible")) reveal(target);
        }}
      >
        <p id={HELP} hidden>
          {texts.chartHelp}
        </p>
        <ReactFlow
          nodes={nodes}
          edges={edges}
          nodeTypes={NODES}
          edgeTypes={EDGES}
          onNodesChange={(changes) => {
            for (const change of changes) {
              if (change.type !== "position" || !change.position || !change.dragging) continue;
              const { id, position } = change;
              setDragged((others) => ({ ...others, [id]: position }));
            }
          }}
          onNodeDragStop={(_event, node) => {
            setDragged({});
            const place = anchored(node.position);
            const before = drawingOf(names.boxes, places).boxes[node.id]!;
            if (place.x !== before.x || place.y !== before.y) settle({ [node.id]: place });
          }}
          onConnect={({ source, sourceHandle, target }) => {
            const outcome = OUTCOMES.find((one) => one === sourceHandle);
            if (outcome && names.boxes.some(({ key }) => key === target)) onLink(source, outcome, target);
          }}
          // From a dot to anywhere on a box.
          connectionMode={ConnectionMode.Strict}
          connectionRadius={WIDTH / 2}
          nodesConnectable={!readOnly}
          nodesFocusable={false}
          edgesFocusable={false}
          elementsSelectable={false}
          nodeDragThreshold={MOVED}
          snapToGrid
          snapGrid={[GRID, GRID]}
          deleteKeyCode={null}
          selectionKeyCode={null}
          zoomOnDoubleClick={false}
          panOnScroll
          minZoom={0.4}
          maxZoom={1.5}
          forceColorMode="light"
          attributionPosition="top-right"
        >
          <Background gap={GRID} size={2} offset={(2 - GRID) / 2} />
          <Zoom
            texts={{ ...t.objects, tidy: texts.tidy }}
            locale={culture}
            focused={chosen ? [chosen] : []}
            tidy={
              !readOnly && Object.keys(places).length > 0
                ? () => {
                    onMove({});
                    requestAnimationFrame(() => void fit());
                  }
                : undefined
            }
          />
        </ReactFlow>
      </section>
    </Shared>
  );
}

const isRefused = (arrow: Arrow, refused: ChartProps["refused"]) =>
  refused !== null && refused.outcome !== null && refused.box === arrow.box && refused.outcome === arrow.outcome;

/** The heads of the arrows are drawn apart from them: they do not follow the style sheet. */
const colorOf = (arrow: Arrow, refused: ChartProps["refused"]) => ({
  color: isRefused(arrow, refused) ? "#a3211b" : arrow.limit && !arrow.isExit ? "#2350c9" : "#7f89a3",
});

/** Moves the box, without scrolling the page. */
function onKeys(event: KeyboardEvent, move: (x: number, y: number) => void) {
  const step = {
    ArrowUp: [0, -1],
    ArrowDown: [0, 1],
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
  }[event.key];
  if (!step || !event.altKey) return;
  event.preventDefault();
  event.stopPropagation();
  move(step[0]!, step[1]!);
}

function BoxShape({ data: { box } }: NodeProps<BoxNode>) {
  const { names, subject, refused, readOnly, onOpen, onStep } = useContext(Shared)!;
  const [name, detail] = [boxText(names, box.key), detailText(names, box)];
  const chosen = subject.type === "box" && subject.box === box.key;
  const wrong = refused?.box === box.key && refused.outcome === null;
  return (
    <>
      <Handle id="in" type="target" position={Position.Left} className="chart-in" isConnectableStart={false} />
      <button
        type="button"
        className={`chart-box nopan${wrong ? " refused" : ""}`}
        title={`${name}\n${detail}`}
        aria-label={`${name}, ${detail}`}
        aria-describedby={readOnly ? undefined : HELP}
        aria-pressed={chosen}
        onClick={() => onOpen({ type: "box", box: box.key, outcome: null })}
        onKeyDown={(event) => {
          if (!readOnly) onKeys(event, (x, y) => onStep(box.key, x, y));
        }}
      >
        <strong>{serviceName(names, box.service)}</strong>
        <span>{detail}</span>
      </button>
      {OUTCOMES.map((outcome) => (
        <Handle
          key={outcome}
          id={outcome}
          type="source"
          position={Position.Bottom}
          title={t.automations.outcomes[outcome]}
          className={`chart-out ${outcome}${chosen && !readOnly ? " shown" : ""}`}
          isConnectable={chosen && !readOnly}
        />
      ))}
    </>
  );
}

function StartShape({ data: { start } }: NodeProps<StartNode>) {
  const { subject, onOpen } = useContext(Shared)!;
  const [when, condition] = start;
  return (
    <>
      <button
        type="button"
        className="chart-box chart-start nopan"
        title={start.filter(Boolean).join("\n")}
        aria-pressed={subject.type === "automation"}
        onClick={() => onOpen({ type: "automation" })}
      >
        <strong>{when}</strong>
        {condition && <span>{condition}</span>}
      </button>
      <Handle id="out" type="source" position={Position.Bottom} className="chart-in" isConnectable={false} />
    </>
  );
}

function EndShape() {
  return (
    <>
      <Handle id="in" type="target" position={Position.Left} className="chart-in" isConnectable={false} />
      <div className="chart-end">{t.automations.end}</div>
    </>
  );
}

function ArrowShape({ id, data, markerEnd }: EdgeProps<ArrowEdge>) {
  const { names, subject, refused, onOpen } = useContext(Shared)!;
  const { arrow } = data!;
  const { from, at, label, outcome, limit, isExit } = arrow;
  const [path] = getSmoothStepPath({
    sourceX: from.x,
    sourceY: from.y,
    sourcePosition: POSITIONS[from.side],
    targetX: at.x,
    targetY: at.y,
    targetPosition: POSITIONS[at.side],
    borderRadius: 8,
    offset: 24,
  });
  const box = names.boxes.find(({ key }) => key === arrow.box);
  const wrong = isRefused(arrow, refused);
  const look = `${limit && !isExit ? " returns" : ""}${wrong ? " refused" : ""}`;
  const line = <BaseEdge id={id} path={path} {...(markerEnd && { markerEnd })} className={`chart-line${look}`} />;
  if (!box || !outcome) return line;
  const way = box[outcome];
  const chosen = subject.type === "box" && subject.box === box.key && subject.outcome === outcome;
  const shift = { top: "-50%, -50%", bottom: "-50%, -50%", left: "-100%, -50%", right: "0, -50%" }[label.side];
  return (
    <>
      {line}
      <EdgeLabelRenderer>
        <button
          type="button"
          className={`chart-label nopan nodrag ${isExit ? "exit" : outcome}${look}`}
          style={{ transform: `translate(${shift}) translate(${label.x}px, ${label.y}px)` }}
          aria-label={`${boxText(names, box.key)}. ${wayText(names, outcome, way)}`}
          aria-pressed={chosen}
          onClick={() => onOpen({ type: "box", box: box.key, outcome })}
        >
          {isExit
            ? limit?.max
              ? t.automations.afterTimes(limit.max)
              : t.automations.exit
            : outcomeText(outcome, way)}
        </button>
      </EdgeLabelRenderer>
    </>
  );
}

const NODES = { box: BoxShape, start: StartShape, end: EndShape };
const EDGES = { arrow: ArrowShape };
