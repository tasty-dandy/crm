/** What the charts of the workflows and of the automations have in common: boxes to look at, to
 * choose, to link and to move, with the hand or with the keyboard. */
import {
  Background,
  ConnectionMode,
  type Edge,
  type EdgeTypes,
  getViewportForBounds,
  type Node,
  type NodeTypes,
  ReactFlow,
  ReactFlowProvider,
  useReactFlow,
  useViewportStore,
} from "@xyflow/react";
import {
  createContext,
  type KeyboardEvent,
  type MouseEvent as ReactMouseEvent,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { Zoom } from "../../diagram/index.ts";
import { culture, t } from "../../i18n/index.ts";
import { Menu, type MenuItem, placeFor } from "../../ui/Menu.tsx";
import { anchored, GRID, type Places, type Shape } from "./drawing.ts";
import "@xyflow/react/dist/base.css";
import "../../diagram/diagram.css";
import "./chart.css";

/** What is drawn when the boxes are at these places. */
export interface Drawn {
  /** Of all of them, those that nobody moved included. */
  boxes: Places;
  nodes: Node[];
  edges: Edge[];
  /** All that is to be seen, when arrows go around the boxes. */
  around?: Shape;
}

/** What a right click offers, or Shift and F10 with the keyboard. */
export interface Offer {
  title: string;
  items: MenuItem[];
  note?: string;
}

/** Where it was asked for: on a box, or on the background. */
export interface Asked {
  box: string | null;
  place: Places[string];
  /** Of all the boxes, as they are seen. */
  boxes: Places;
}

interface CanvasProps {
  label: string;
  /** How to use it with the keyboard. */
  help: string;
  tidy: string;
  /** Of those that someone moved. */
  places: Places;
  draw: (places: Places) => Drawn;
  /** Key of the box that is chosen. */
  chosen: string | null;
  readOnly: boolean;
  nodeTypes: NodeTypes;
  edgeTypes: EdgeTypes;
  /** How far from the middle of a box an arrow can be let go, in pixels. */
  reach: number;
  onMove: (places: Places) => void;
  /** `null` when there is nothing to offer there. */
  menuOf?: (asked: Asked) => Offer | null;
  /** `handle`: where the arrow leaves. */
  onLink: (from: string, handle: string | null, to: string) => void;
}

/** In pixels. Below, the hand only shook during a click. */
const MOVED = 4;
/** The smallest zoom. */
const FARTHEST = 0.4;
const AROUND = { top: "32px", right: "32px", bottom: "72px", left: "32px" } as const;
/** Id of the text telling how to use it with the keyboard. */
const HELP = "chart-help";

type Step = (box: string, x: number, y: number) => void;
const Steps = createContext<Step | null>(null);

/** What the button of a box needs to be moved with the keyboard. Nothing when nothing moves. */
export function useSteps(box: string) {
  const step = useContext(Steps);
  if (!step) return {};
  return {
    "aria-describedby": HELP,
    onKeyDown: (event: KeyboardEvent) => onKeys(event, (x, y) => step(box, x, y)),
  };
}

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

/** The size of something drawn. Without it, the arrows are lost each time a box moves. */
export const sized = (width: number, height: number) => ({
  width,
  height,
  measured: { width, height },
});

export function Canvas(props: CanvasProps) {
  return (
    <ReactFlowProvider>
      <Inside {...props} />
    </ReactFlowProvider>
  );
}

function Inside({
  label,
  help,
  tidy,
  places,
  draw,
  chosen,
  readOnly,
  nodeTypes,
  edgeTypes,
  reach,
  onMove,
  menuOf,
  onLink,
}: CanvasProps) {
  const flow = useReactFlow();
  const frame = useRef<HTMLElement>(null);
  const width = useViewportStore((state) => state.width);
  const height = useViewportStore((state) => state.height);
  /** Where the one being dragged is, until it is let go. */
  const [dragged, setDragged] = useState<Places>({});
  const drawing = useMemo(() => draw({ ...places, ...dragged }), [draw, places, dragged]);
  const { boxes } = drawing;
  const count = Object.keys(boxes).length;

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
  const shown = useRef(drawing);
  useEffect(() => {
    shown.current = drawing;
  });
  const fit = (least = 0.6) => {
    const { around } = shown.current;
    if (!around) return flow.fitView({ padding: AROUND, maxZoom: 1, minZoom: least });
    return flow.setViewport(getViewportForBounds(around, width, height, least, 1, AROUND));
  };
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

  const [menu, setMenu] = useState<(Offer & { box: string | null; x: number; y: number }) | null>(null);
  const openMenu = (event: MouseEvent | ReactMouseEvent, box: string | null) => {
    const at = placeFor(event, event.target as Element);
    const place = flow.screenToFlowPosition(at);
    const offer = menuOf?.({ box, place, boxes });
    if (!offer) return;
    event.preventDefault();
    setMenu({ ...offer, ...at, box });
  };

  /** Everything stays where it is seen, once something was moved. */
  const settle = (moved: Places) => onMove({ ...boxes, ...moved });
  const step = useCallback(
    (box: string, x: number, y: number) => {
      const place = boxes[box]!;
      settle({ [box]: anchored({ x: place.x + x * GRID, y: place.y + y * GRID }) });
    },
    // oxlint-disable-next-line react/exhaustive-deps -- made again with each change of the page
    [boxes, onMove],
  );
  return (
    <Steps value={readOnly ? null : step}>
      {/* Only watches where the focus is. */}
      {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions */}
      <section
        ref={frame}
        className="dg chart"
        aria-label={label}
        onFocus={({ target }) => {
          if (target.closest(".react-flow__viewport") && target.matches(":focus-visible")) reveal(target);
        }}
      >
        <p id={HELP} hidden>
          {help}
        </p>
        <ReactFlow
          nodes={drawing.nodes}
          edges={drawing.edges}
          nodeTypes={nodeTypes}
          edgeTypes={edgeTypes}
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
            const before = draw(places).boxes[node.id]!;
            if (place.x !== before.x || place.y !== before.y) settle({ [node.id]: place });
          }}
          onPaneContextMenu={(event) => openMenu(event, null)}
          onNodeContextMenu={(event, { id }) => openMenu(event, id)}
          onConnect={({ source, sourceHandle, target }) => {
            if (boxes[source] && boxes[target]) onLink(source, sourceHandle, target);
          }}
          // From a dot to anywhere on a box.
          connectionMode={ConnectionMode.Strict}
          connectionRadius={reach}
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
          minZoom={FARTHEST}
          maxZoom={1.5}
          forceColorMode="light"
          attributionPosition="top-right"
        >
          <Background gap={GRID} size={2} offset={(2 - GRID) / 2} />
          <Zoom
            texts={{ ...t.objects, tidy }}
            locale={culture}
            focused={chosen ? [chosen] : []}
            fit={() => void fit(FARTHEST)}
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
        {menu && (
          <Menu
            {...menu}
            onClose={(isChosen) => {
              setMenu(null);
              if (isChosen || menu.box === null) return;
              frame.current
                ?.querySelector<HTMLElement>(`[data-id="${CSS.escape(menu.box)}"] .chart-box`)
                ?.focus({ preventScroll: true });
            }}
          />
        )}
      </section>
    </Steps>
  );
}

/** The two ways to look at it. */
export type View = "chart" | "list";

export function Views({ view, onChange }: { view: View; onChange: (view: View) => void }) {
  const texts = t.automations.views;
  return (
    <fieldset className="chart-views">
      <legend className="visually-hidden">{texts.label}</legend>
      {(["chart", "list"] as const).map((one) => (
        <button key={one} type="button" aria-pressed={view === one} onClick={() => onChange(one)}>
          {texts[one]}
        </button>
      ))}
    </fieldset>
  );
}

/** A chart needs room: the list comes first on a phone. */
export const firstView = (): View => (matchMedia("(max-width: 800px)").matches ? "list" : "chart");
