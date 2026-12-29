import {
  Background,
  type Edge,
  type EdgeProps,
  BaseEdge,
  ConnectionMode,
  getBezierPath,
  getSmoothStepPath,
  Handle,
  type Node,
  type NodeProps,
  Panel,
  Position,
  ReactFlow,
  ReactFlowProvider,
  useReactFlow,
  useViewportStore,
} from "@xyflow/react";
import { createContext, type KeyboardEvent, useContext, useEffect, useMemo, useRef } from "react";
import { heightOf, positionsOf, type Side, sidesOf, WIDTH, widthOf } from "./layout.ts";
import type { DiagramLink, DiagramProps, DiagramTable, Selection } from "./types.ts";
import "@xyflow/react/dist/base.css";
import "./diagram.css";

/** Below, nothing can be read: the rest is reached by moving the diagram. */
const SMALLEST = 0.75;
const MARGIN = 16;

const POSITIONS: Record<Side, Position> = {
  left: Position.Left,
  right: Position.Right,
  top: Position.Top,
  bottom: Position.Bottom,
};
/** Where a link is tied: a side of a field, or of the table itself. */
const tie = (side: Side, field = "") => `${side} ${field}`;

/** Id of the text telling how to go through a table. */
const HELP = "dg-help";

type TableNode = Node<{ table: DiagramTable; ties: string[] }, "table">;
type LinkEdge = Edge<{ link: DiagramLink; round: boolean }, "link">;

const Shared = createContext<Pick<DiagramProps, "selected" | "onSelect"> | null>(null);

/** Tables and what links them, to look at and to choose from. Moves nothing itself. */
export function Diagram(props: DiagramProps) {
  return (
    <ReactFlowProvider>
      <Canvas {...props} />
    </ReactFlowProvider>
  );
}

function Canvas({ tables, links, selected, onSelect, legend, texts, locale }: DiagramProps) {
  const frame = useRef<HTMLElement>(null);
  const flow = useReactFlow();
  const width = useViewportStore((state) => state.width);
  const whole = widthOf(tables);

  const nodes = useMemo(() => {
    const positions = positionsOf(tables);
    const ties = links.flatMap((link) => {
      const [start, end] = sidesOf(link, tables);
      return [
        { table: link.from.table, id: tie(start, link.from.field) },
        { table: link.to, id: tie(end) },
      ];
    });
    return tables.map((table): TableNode => {
      const own = ties.filter((one) => one.table === table.key).map(({ id }) => id);
      return {
        id: table.key,
        type: "table",
        position: positions.get(table.key)!,
        width: WIDTH,
        height: heightOf(table),
        data: { table, ties: [...new Set(own)] },
      };
    });
  }, [tables, links]);

  const selectedLink = selected?.kind === "link" ? selected.link : null;
  const edges = useMemo(
    () =>
      links.map((link): LinkEdge => {
        const [start, end] = sidesOf(link, tables);
        return {
          id: link.key,
          type: "link",
          source: link.from.table,
          sourceHandle: tie(start, link.from.field),
          target: link.to,
          targetHandle: tie(end),
          selected: link.key === selectedLink,
          data: { link, round: start === end },
          ariaLabel: link.label,
          ariaRole: "button",
          domAttributes: {
            "aria-roledescription": texts.link,
            "aria-pressed": link.key === selectedLink,
          },
        };
      }),
    [links, tables, selectedLink, texts],
  );

  // As wide as possible, from the top: the first table is the one asked for.
  useEffect(() => {
    if (!width) return;
    const zoom = Math.min(1, Math.max(SMALLEST, (width - 2 * MARGIN) / whole));
    const x = Math.max(MARGIN, (width - whole * zoom) / 2);
    void flow.setViewport({ x, y: MARGIN, zoom });
  }, [flow, width, whole]);

  /** What is chosen elsewhere, or reached with the keyboard, may be out of sight. */
  function reveal(element: Element) {
    const around = frame.current!.getBoundingClientRect();
    const place = element.getBoundingClientRect();
    const shift = (start: number, end: number, from: number, to: number) =>
      start < from ? from - start : end > to ? Math.max(to - end, from - start) : 0;
    const x = shift(place.left, place.right, around.left + MARGIN, around.right - MARGIN);
    const y = shift(place.top, place.bottom, around.top + MARGIN, around.bottom - 3 * MARGIN);
    if (!x && !y) return;
    const now = flow.getViewport();
    void flow.setViewport({ ...now, x: now.x + x, y: now.y + y });
  }
  const chosen = selected?.kind !== "link" && selected ? JSON.stringify(selected) : null;
  useEffect(() => {
    if (!chosen || !width) return;
    // After the diagram took its place.
    const wait = requestAnimationFrame(() => {
      const element = frame.current?.querySelector(".dg-table [aria-pressed='true']");
      if (element) reveal(element);
    });
    return () => cancelAnimationFrame(wait);
    // oxlint-disable-next-line react/exhaustive-deps -- only when the choice changes
  }, [chosen, width]);

  const shared = useMemo(() => ({ selected, onSelect }), [selected, onSelect]);
  return (
    <Shared value={shared}>
      {/* Only watches where the focus is. */}
      {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions */}
      <section
        ref={frame}
        className="dg"
        aria-label={texts.title}
        onFocus={({ target }) => {
          if (target.closest(".react-flow__viewport") && target.matches(":focus-visible")) {
            reveal(target);
          }
        }}
      >
        <p id={HELP} hidden>
          {texts.tableHelp}
        </p>
        <ReactFlow
          nodes={nodes}
          edges={edges}
          nodeTypes={NODES}
          edgeTypes={EDGES}
          // Chosen with a click, or with the keyboard.
          onEdgesChange={(changes) => {
            const chosen = links.find(({ key }) =>
              changes.getForEdge(key).some((change) => change.type === "select" && change.selected),
            );
            if (chosen) onSelect({ kind: "link", link: chosen.key });
          }}
          // A link can end on any side.
          connectionMode={ConnectionMode.Loose}
          nodesDraggable={false}
          nodesConnectable={false}
          nodesFocusable={false}
          selectNodesOnDrag={false}
          deleteKeyCode={null}
          selectionKeyCode={null}
          multiSelectionKeyCode={null}
          zoomOnDoubleClick={false}
          panOnScroll
          minZoom={0.4}
          maxZoom={1.5}
          forceColorMode="light"
          attributionPosition="top-right"
          ariaLabelConfig={{ "edge.a11yDescription.default": texts.linkHelp }}
        >
          <Background gap={20} />
          {legend && (
            <Panel position="bottom-left" className="dg-panel dg-legend">
              {legend}
            </Panel>
          )}
          <Zoom texts={texts} locale={locale} />
        </ReactFlow>
      </section>
    </Shared>
  );
}

function Zoom({ texts, locale }: Pick<DiagramProps, "texts" | "locale">) {
  const flow = useReactFlow();
  const zoom = useViewportStore((state) => state.transform[2]);
  const percent = zoom.toLocaleString(locale, { style: "percent" });
  return (
    <Panel position="bottom-right" className="dg-panel dg-zoom">
      <button type="button" aria-label={texts.zoomOut} onClick={() => void flow.zoomOut()}>
        −
      </button>
      <button type="button" aria-label={texts.zoom(percent)} onClick={() => void flow.zoomTo(1)}>
        {percent}
      </button>
      <button type="button" aria-label={texts.zoomIn} onClick={() => void flow.zoomIn()}>
        +
      </button>
    </Panel>
  );
}

/** One stop of the Tab key for each table, then the arrows inside. */
function onArrow(event: KeyboardEvent<HTMLElement>) {
  const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
  if (!step) return;
  const buttons = [...event.currentTarget.querySelectorAll("button")];
  const next = buttons[buttons.indexOf(event.target as HTMLButtonElement) + step];
  event.preventDefault();
  event.stopPropagation();
  next?.focus();
}

function Table({ data: { table, ties } }: NodeProps<TableNode>) {
  const { selected, onSelect } = useContext(Shared)!;
  const isSelected = (selection: Selection) =>
    JSON.stringify(selected) === JSON.stringify(selection);
  const own: Selection = { kind: "table", table: table.key };
  const tied = (field: string, sides: Side[]) =>
    ties
      .filter((id) => sides.some((side) => id === tie(side, field)))
      .map((id) => (
        <Handle
          key={id}
          id={id}
          type="source"
          position={POSITIONS[id.split(" ")[0] as Side]}
          isConnectable={false}
        />
      ));
  return (
    // Its lines are the buttons: only the arrows are heard here.
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions
    <div
      // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- only the name of the table
      role="group"
      aria-label={table.label}
      className={`dg-table dg-${table.tone}${isSelected(own) ? " dg-chosen" : ""}`}
      onKeyDown={onArrow}
    >
      <div className="dg-line">
        <button
          type="button"
          className="dg-title"
          aria-label={table.label}
          aria-describedby={HELP}
          aria-pressed={isSelected(own)}
          onClick={() => onSelect(own)}
        >
          {table.title}
        </button>
        {tied("", ["left", "right"])}
      </div>
      {table.fields.map(({ key, label, detail, added }) => {
        const selection: Selection = { kind: "field", table: table.key, field: key };
        return (
          <div key={key} className="dg-line">
            <button
              type="button"
              className={`dg-field${added ? " dg-added" : ""}`}
              tabIndex={-1}
              title={label}
              aria-pressed={isSelected(selection)}
              onClick={() => onSelect(selection)}
            >
              <span className="dg-name">{label}</span> <span className="dg-detail">{detail}</span>
            </button>
            {tied(key, ["left", "right"])}
          </div>
        );
      })}
      {tied("", ["top", "bottom"])}
    </div>
  );
}

function Link(props: EdgeProps<LinkEdge>) {
  const { id, data, sourceX, sourceY, sourcePosition, targetX, targetY, targetPosition } = props;
  const [path] = data!.round
    ? getSmoothStepPath({ ...props, borderRadius: 10, offset: 24 })
    : getBezierPath(props);
  const [start, end] = data!.link.ends;
  return (
    <>
      <BaseEdge id={id} path={path} interactionWidth={24} />
      <End text={start} x={sourceX} y={sourceY} side={sourcePosition} below={sourceY > targetY} />
      <End text={end} x={targetX} y={targetY} side={targetPosition} below={targetY > sourceY} />
    </>
  );
}

function End({
  text,
  x,
  y,
  side,
  below,
}: {
  text: string;
  x: number;
  y: number;
  side: Position;
  /** Away from the line, which comes from above. */
  below: boolean;
}) {
  const dy = below ? 15 : -7;
  const place = {
    [Position.Left]: { dx: -8, dy },
    [Position.Right]: { dx: 8, dy },
    [Position.Top]: { dx: 8, dy: -8 },
    [Position.Bottom]: { dx: 8, dy: 17 },
  }[side];
  return (
    <text
      aria-hidden="true"
      className="dg-end"
      x={x + place.dx}
      y={y + place.dy}
      textAnchor={side === Position.Left ? "end" : "start"}
    >
      {text}
    </text>
  );
}

const NODES = { table: Table };
const EDGES = { link: Link };
