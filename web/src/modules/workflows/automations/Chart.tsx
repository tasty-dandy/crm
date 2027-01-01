/** An automation as boxes and arrows, to look at, to choose from, to link and to arrange. */
import {
  BaseEdge,
  type Edge,
  EdgeLabelRenderer,
  type EdgeProps,
  getSmoothStepPath,
  Handle,
  MarkerType,
  type Node,
  type NodeProps,
  Position,
} from "@xyflow/react";
import { createContext, useCallback, useContext } from "react";
import type { AutomationBox } from "../../../api/types/AutomationBox.ts";
import { t } from "../../../i18n/index.ts";
import { Canvas, type Drawn, sized, useSteps } from "../Canvas.tsx";
import { HEIGHT, type Places, type Side, WIDTH } from "../drawing.ts";
import type { Spot, Subject } from "./draft.ts";
import { type Outcome, OUTCOMES } from "./graph.ts";
import { type Arrow, drawingOf, END_HEIGHT, END_WIDTH } from "./layout.ts";
import { boxText, detailText, type Names, outcomeText, serviceName, wayText } from "./words.ts";

interface SharedProps {
  names: Names;
  subject: Subject;
  /** What the server refuses. */
  refused: Spot | null;
  readOnly: boolean;
  onOpen: (subject: Subject) => void;
}

interface ChartProps extends SharedProps {
  name: string;
  places: Places;
  /** « Quand : … », then on which condition. */
  start: [string, string];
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

type BoxNode = Node<{ box: AutomationBox }, "box">;
type StartNode = Node<{ start: [string, string] }, "start">;
type ArrowEdge = Edge<{ arrow: Arrow }, "arrow">;

const Shared = createContext<SharedProps | null>(null);

export function Chart({ name, places, start, onMove, onLink, ...shared }: ChartProps) {
  const { names, subject, refused, readOnly } = shared;
  const texts = t.automations;
  const { boxes } = names;
  const draw = useCallback(
    (places: Places): Drawn => {
      const drawing = drawingOf(boxes, places);
      return {
        boxes: drawing.boxes,
        nodes: [
          ...(drawing.start
            ? [
                {
                  id: START,
                  type: "start",
                  position: drawing.start,
                  ...sized(WIDTH, HEIGHT),
                  draggable: false,
                  data: { start },
                },
              ]
            : []),
          ...boxes.map((box) => ({
            id: box.key,
            type: "box",
            position: drawing.boxes[box.key]!,
            ...sized(WIDTH, HEIGHT),
            draggable: !readOnly,
            data: { box },
          })),
          ...Object.entries(drawing.ends).map(([key, position]) => ({
            id: key,
            type: "end",
            position,
            ...sized(END_WIDTH, END_HEIGHT),
            draggable: false,
            data: {},
          })),
        ],
        edges: drawing.arrows.map((arrow) => ({
          id: arrow.key,
          type: "arrow",
          source: arrow.box ?? START,
          sourceHandle: arrow.outcome ?? "out",
          target: arrow.to,
          targetHandle: "in",
          focusable: false,
          selectable: false,
          markerEnd: { type: MarkerType.ArrowClosed, width: 18, height: 18, ...colorOf(arrow, refused) },
          data: { arrow },
        })),
      };
    },
    [boxes, readOnly, refused, start],
  );
  return (
    <Shared value={shared}>
      <Canvas
        label={texts.chartOf(name)}
        help={texts.chartHelp}
        tidy={texts.tidy}
        places={places}
        draw={draw}
        chosen={subject.type === "box" ? subject.box : null}
        readOnly={readOnly}
        nodeTypes={NODES}
        edgeTypes={EDGES}
        reach={WIDTH / 2}
        onMove={onMove}
        onLink={(from, handle, to) => {
          const outcome = OUTCOMES.find((one) => one === handle);
          if (outcome) onLink(from, outcome, to);
        }}
      />
    </Shared>
  );
}

const isRefused = (arrow: Arrow, refused: Spot | null) =>
  refused !== null && refused.outcome !== null && refused.box === arrow.box && refused.outcome === arrow.outcome;

/** The heads of the arrows are drawn apart from them: they do not follow the style sheet. */
const colorOf = (arrow: Arrow, refused: Spot | null) => ({
  color: isRefused(arrow, refused) ? "#a3211b" : arrow.limit && !arrow.isExit ? "#2350c9" : "#7f89a3",
});

function BoxShape({ data: { box } }: NodeProps<BoxNode>) {
  const { names, subject, refused, readOnly, onOpen } = useContext(Shared)!;
  const steps = useSteps(box.key);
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
        aria-pressed={chosen}
        onClick={() => onOpen({ type: "box", box: box.key, outcome: null })}
        {...steps}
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
