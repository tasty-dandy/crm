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
  SelectionMode,
  useReactFlow,
  useUpdateNodeInternals,
  useViewportStore,
} from "@xyflow/react";
import {
  createContext,
  type KeyboardEvent,
  type MouseEvent,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import {
  framed,
  heightOf,
  linesOf,
  NOTE,
  type Point,
  startOf,
  type Side,
  sidesOf,
  WIDTH,
  anchored,
  GRID,
  ROW,
} from "./layout.ts";
import { Icon } from "../ui/Icon.tsx";
import { Menu, placeFor } from "../ui/Menu.tsx";
import type {
  DiagramLink,
  DiagramProps,
  DiagramTable,
  DiagramTexts,
  Renaming,
  Selection,
} from "./types.ts";
import "@xyflow/react/dist/base.css";
import "./diagram.css";

const MARGIN = 16;
/** The margin, and at the bottom the buttons and the legend. */
const BELOW = MARGIN + 64;
/** The links that go round the tables. */
const BESIDE = 32;
/** Above the buttons and the legend. */
const AROUND = { top: "16px", right: "24px", bottom: "64px", left: "24px" } as const;
/** In pixels. Below, the hand only shook during a click. */
const MOVED = 4;
/** Size of an anchor. They are drawn in the middle of the squares unless moved back by half of one. */
const DOT = 2;

const POSITIONS: Record<Side, Position> = {
  left: Position.Left,
  right: Position.Right,
  top: Position.Top,
  bottom: Position.Bottom,
};
/** Where a link is tied: a side of a field, or of the table itself. */
const tie = (side: Side, field = "") => `${side} ${field}`;
/** The line of a table that a link leaves or reaches. Without a field, its title. */
const lineOf = (table: string, field = "") => `${table} ${field}`;

/** Id of the text telling how to go through a table. */
const HELP = "dg-help";

type TableNode = Node<{ table: DiagramTable; tied: string[] }, "table">;
type LinkEdge = Edge<{ link: DiagramLink; round: boolean }, "link">;

interface SharedProps extends Pick<DiagramProps, "selected"> {
  /** The lines at both ends of the link chosen. */
  linked: string[];
  onChoose: (selection: Selection, event: MouseEvent) => void;
  /** The only tables that can be chosen now, if one is to be pointed at. */
  pickable: string[] | undefined;
  /** The name that is being typed. */
  editing: Editing | null;
  onEdit: (editing: Editing) => void;
  /** `null`: gives up. Tells whether it is done. */
  onNamed: (name: string | null) => Promise<boolean>;
  onMenu: (target: Selection, event: MouseEvent) => void;
  texts: Pick<DiagramTexts, "fieldName" | "rename">;
}
/** `field`: none for the table itself, `null` for a new one. */
interface Editing {
  table: string;
  field?: string | null;
}
interface OpenMenu {
  target: Selection | null;
  x: number;
  y: number;
  /** Where the focus was. */
  from: Element | null;
}
const Shared = createContext<SharedProps | null>(null);

/**
 * Tables and what links them, to look at, to choose from and to arrange.
 * Where the tables are moved to is forgotten with the diagram, unless `onMove` keeps it.
 */
export function Diagram(props: DiagramProps) {
  return (
    <ReactFlowProvider>
      <Canvas {...props} />
    </ReactFlowProvider>
  );
}

function Canvas({
  tables,
  links,
  selected,
  onSelect,
  picking,
  places,
  onMove,
  onTidy,
  onRename,
  onAdd,
  menuOf,
  opening,
  legend,
  texts,
  locale,
}: DiagramProps) {
  const frame = useRef<HTMLElement>(null);
  const flow = useReactFlow();
  const width = useViewportStore((state) => state.width);
  const height = useViewportStore((state) => state.height);

  const [moved, setMoved] = useState<ReadonlyMap<string, Point>>(new Map());
  // They were kept, or someone else moved some.
  const [kept, setKept] = useState(places);
  if (kept !== places) {
    setKept(places);
    setMoved(new Map());
  }
  const [typing, setTyping] = useState<Editing | null>(null);
  // Nothing is named while a table is to be pointed at.
  const editing = picking ? null : typing;
  const [menu, setMenu] = useState<OpenMenu | null>(null);
  const openMenu = useCallback(
    (target: Selection | null, event: MouseEvent | globalThis.MouseEvent) => {
      if (!menuOf || picking) return;
      event.preventDefault();
      const line = (event.target as Element).closest("button");
      setMenu({ target, ...placeFor(event, line), from: line ?? document.activeElement });
    },
    [menuOf, picking],
  );
  // Read again while it is open: what it offers may still be on its way.
  const offered = menu && menuOf?.(menu.target);
  const growing = editing?.field === null ? editing.table : null;
  const isKept = tables.some(({ key }) => places?.[key]);
  const arranged = isKept || moved.size > 0;
  /** Where the tables are before anyone moves them here. */
  const start = useMemo(() => startOf(tables, places), [tables, places]);
  const boxes = useMemo(() => {
    return new Map(
      tables.map((table) => {
        const { key } = table;
        const height = heightOf(table) + (key === growing ? ROW : 0);
        return [key, { ...(moved.get(key) ?? start.get(key)!), height }];
      }),
    );
  }, [tables, start, moved, growing]);

  const selectedLink = selected?.kind === "link" ? selected.link : null;
  const selectedTable = selected && selected.kind !== "link" ? selected.table : null;
  // The tables that move together. Empty: only the one chosen.
  const [group, setGroup] = useState<ReadonlySet<string>>(new Set());
  const together = useMemo(
    () => (group.size || !selectedTable ? group : new Set([selectedTable])),
    [group, selectedTable],
  );
  // Something else was chosen, here or in the rest of the screen.
  const [before, setBefore] = useState(selected);
  if (before !== selected) {
    setBefore(selected);
    if (!selectedTable || !group.has(selectedTable)) setGroup(new Set());
  }
  /** The lasso also takes the links of its tables: nobody chose them. */
  const lasso = useRef(false);

  const nodes = useMemo(
    () =>
      tables.map((table): TableNode => {
        const { x, y, height } = boxes.get(table.key)!;
        const tied = links.flatMap(({ from, to }) => [
          ...(from.table === table.key ? [from.field ?? ""] : []),
          ...(to === table.key ? [""] : []),
        ]);
        return {
          id: table.key,
          type: "table",
          position: { x, y },
          width: WIDTH,
          height,
          // Without it, the links are lost each time a table moves.
          measured: { width: WIDTH, height },
          selected: together.has(table.key),
          data: { table, tied: [...new Set(tied)] },
        };
      }),
    [tables, links, boxes, together],
  );

  // Where the links are tied is only read again when asked.
  const readAgain = useUpdateNodeInternals();
  useEffect(() => readAgain(tables.map(({ key }) => key)), [readAgain, tables, links]);
  const edges = useMemo(
    () =>
      links.map((link): LinkEdge => {
        const [start, end] = sidesOf(link, boxes);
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
    [links, boxes, selectedLink, texts],
  );

  // All of it in the middle, each time something else is opened.
  // The same once the tables are back in their place. Then the place chosen by whoever looks at it is kept, whatever its size becomes.
  const opened = `${opening ?? ""} ${tables.map(({ key }) => key).join(" ")}`;
  const placed = useRef("");
  const wasArranged = useRef(arranged);
  useEffect(() => {
    const tidied = wasArranged.current && !arranged;
    wasArranged.current = arranged;
    if (!width || !height || (placed.current === opened && !tidied)) return;
    placed.current = opened;
    const room = { x: BESIDE, y: MARGIN, width: width - 2 * BESIDE, height: height - BELOW };
    void flow.setViewport(framed(boxes.values(), room));
  }, [flow, width, height, opened, arranged, boxes]);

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

  const link = links.find(({ key }) => key === selectedLink);
  const shared = useMemo(
    () => ({
      selected,
      linked: link ? [lineOf(link.from.table, link.from.field), lineOf(link.to)] : [],
      pickable: picking?.tables,
      onChoose(selection: Selection, event: MouseEvent) {
        if (picking) {
          const table = selection.kind === "link" ? "" : selection.table;
          if (picking.tables.includes(table)) picking.onPick(table);
          return;
        }
        // Only adds the table to those that move together, or takes it out.
        if (event.shiftKey || selection.kind === "link") return;
        setGroup(new Set([selection.table]));
        onSelect(selection);
      },
      editing,
      onEdit: (next: Editing) => {
        if (!picking) setTyping(next);
      },
      async onNamed(name: string | null) {
        if (!editing) return true;
        const { table, field } = editing;
        const done =
          name === null ||
          (field === null
            ? await onAdd?.(table, name)
            : await onRename?.(field ? { kind: "field", table, field } : { kind: "table", table }, name));
        // Another one may be typed since.
        if (done) setTyping((now) => (now === editing ? null : now));
        return Boolean(done);
      },
      onMenu: openMenu,
      texts,
    }),
    [selected, link, onSelect, picking, editing, onAdd, onRename, openMenu, texts],
  );
  const focused = link ? [link.from.table, link.to] : [...together];
  return (
    <Shared value={shared}>
      {/* Only watches where the focus is. */}
      {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions */}
      <section
        ref={frame}
        className={picking ? "dg dg-picking" : "dg"}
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
          onNodesChange={(changes) => {
            const now = new Map(moved);
            const chosen = new Set(together);
            for (const change of changes) {
              if (change.type === "position" && change.position) {
                const { x, y } = start.get(change.id)!;
                const back = change.position.x === x && change.position.y === y;
                if (back) now.delete(change.id);
                else now.set(change.id, change.position);
              } else if (change.type === "select") {
                if (change.selected) chosen.add(change.id);
                else chosen.delete(change.id);
              }
            }
            setMoved(now);
            setGroup(chosen);
          }}
          onNodeDragStop={(_event, _node, dragged) => {
            const places = dragged.map(({ id, position }) => [id, anchored(position)] as const);
            // Not when they came back to where they were.
            const away = places.some(([id, { x, y }]) => {
              const before = start.get(id)!;
              return x !== before.x || y !== before.y;
            });
            if (away) onMove?.(Object.fromEntries(places));
          }}
          onSelectionStart={() => {
            lasso.current = true;
          }}
          onSelectionEnd={() => {
            lasso.current = false;
          }}
          // Chosen with a click, or with the keyboard.
          onEdgesChange={(changes) => {
            if (lasso.current || picking) return;
            const chosen = links.find(({ key }) =>
              changes.getForEdge(key).some((change) => change.type === "select" && change.selected),
            );
            if (chosen) onSelect({ kind: "link", link: chosen.key });
          }}
          // A link can end on any side.
          connectionMode={ConnectionMode.Loose}
          nodesConnectable={false}
          nodesFocusable={false}
          nodeDragThreshold={MOVED}
          snapToGrid
          snapGrid={[GRID, GRID]}
          deleteKeyCode={null}
          // On the background, the main button draws a lasso and the others move the whole.
          selectionOnDrag
          selectionMode={SelectionMode.Partial}
          panOnDrag={[1, 2]}
          selectionKeyCode={null}
          multiSelectionKeyCode="Shift"
          // Only without moving: the same button moves the whole.
          onPaneContextMenu={(event) => openMenu(null, event)}
          zoomOnDoubleClick={false}
          panOnScroll
          minZoom={0.4}
          maxZoom={1.5}
          forceColorMode="light"
          attributionPosition="top-right"
          ariaLabelConfig={{ "edge.a11yDescription.default": texts.linkHelp }}
        >
          <Background gap={GRID} size={DOT} offset={(DOT - GRID) / 2} />
          {legend && (
            <Panel position="bottom-left" className="dg-panel dg-legend">
              {legend}
            </Panel>
          )}
          <Zoom
            texts={texts}
            locale={locale}
            focused={focused}
            tidy={
              moved.size > 0 || (isKept && onTidy)
                ? () => {
                    setMoved(new Map());
                    if (isKept) onTidy?.();
                  }
                : undefined
            }
          />
        </ReactFlow>
        {menu && offered && (
          <Menu
            key={`${menu.x} ${menu.y} ${offered.title}`}
            {...offered}
            x={menu.x}
            y={menu.y}
            onClose={(chosen) => {
              setMenu(null);
              if (!chosen && menu.from instanceof HTMLElement) {
                menu.from.focus({ preventScroll: true });
              }
            }}
          />
        )}
      </section>
    </Shared>
  );
}

interface ZoomProps extends Pick<DiagramProps, "locale"> {
  texts: Pick<DiagramTexts, "zoomIn" | "zoomOut" | "zoom" | "fit" | "focus" | "tidy">;
  /** The tables to go to. */
  focused: string[];
  /** Puts the tables back, if there are some to. */
  tidy: (() => void) | undefined;
  /** Shows all of it, when there is more to see than its tables. */
  fit?: (() => void) | undefined;
}

export function Zoom({ texts, locale, focused, tidy, fit }: ZoomProps) {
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
      <button
        type="button"
        aria-label={texts.fit}
        title={texts.fit}
        onClick={fit ?? (() => void flow.fitView({ padding: AROUND, maxZoom: 1 }))}
      >
        <Shape path="M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5" />
      </button>
      <button
        type="button"
        aria-label={texts.focus}
        title={texts.focus}
        disabled={focused.length === 0}
        onClick={() => {
          const nodes = focused.map((id) => ({ id }));
          void flow.fitView({ nodes, padding: AROUND, maxZoom: 1 });
        }}
      >
        <Shape path="M12 2v5M12 17v5M2 12h5M17 12h5M12 7a5 5 0 1 0 0 10 5 5 0 1 0 0-10z" />
      </button>
      <button
        type="button"
        aria-label={texts.tidy}
        title={texts.tidy}
        disabled={!tidy}
        onClick={tidy}
      >
        <Shape path="M4 5h7v5H4zM15 5h5v5h-5zM4 14h7v5H4zM15 14h5v5h-5z" />
      </button>
    </Panel>
  );
}

function Shape({ path }: { path: string }) {
  return (
    <svg aria-hidden="true" viewBox="0 0 24 24" width="18" height="18">
      <path d={path} fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" />
    </svg>
  );
}

/** One stop of the Tab key for each table, then the arrows inside. */
function onArrow(event: KeyboardEvent<HTMLElement>) {
  // They act on the button, not on the place of the table.
  if (/^(Arrow|Enter|Escape)/.test(event.key)) event.stopPropagation();
  const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
  if (!step) return;
  const buttons = [...event.currentTarget.querySelectorAll("button")];
  const next = buttons[buttons.indexOf(event.target as HTMLButtonElement) + step];
  event.preventDefault();
  next?.focus();
}

/** The name of something, typed in its place. Enter or going elsewhere keeps it, Escape does not. */
function NameInput({ label, name, back }: { label: string; name: string; back: () => void }) {
  const { onNamed } = useContext(Shared)!;
  const [text, setText] = useState(name);
  const [busy, setBusy] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  /** Said at once: the next event comes before the screen changes. */
  const over = useRef(false);
  useEffect(() => {
    input.current!.focus({ preventScroll: true });
    input.current!.select();
  }, []);
  async function end(typed: string | null, byKey: boolean) {
    if (over.current) return;
    over.current = true;
    const wanted = typed?.trim();
    setBusy(true);
    const done = await onNamed(wanted && wanted !== name ? wanted : null);
    if (done) {
      if (byKey) back();
      return;
    }
    over.current = false;
    setBusy(false);
  }
  return (
    <input
      ref={input}
      // Typing neither moves the table nor the diagram.
      className="dg-input nodrag nopan"
      aria-label={label}
      value={text}
      readOnly={busy}
      aria-busy={busy}
      onChange={({ target }) => setText(target.value)}
      onKeyDown={(event) => {
        event.stopPropagation();
        if (event.nativeEvent.isComposing) return;
        if (event.key === "Enter") void end(text, true);
        if (event.key === "Escape") void end(null, true);
      }}
      onBlur={({ target }) => {
        // Only another window came in front.
        if (document.activeElement !== target) void end(text, false);
      }}
    />
  );
}

function Table({ data: { table, tied }, selected: chosen }: NodeProps<TableNode>) {
  const { selected, linked, onChoose, pickable, editing, onEdit, onMenu, texts } = useContext(Shared)!;
  const frame = useRef<HTMLDivElement>(null);
  /** To the line that was typed, or to the last one, to add another field. */
  const back = (line: string) => () =>
    requestAnimationFrame(() => {
      const lines = frame.current?.querySelectorAll<HTMLElement>("[data-line]") ?? [];
      [...lines].find(({ dataset }) => dataset["line"] === line)?.focus({ preventScroll: true });
    });
  const isEdited = (field?: string | null) =>
    editing?.table === table.key && editing.field === field;
  /** With the mouse, or with the key that does it in lists of files. */
  const named = (renaming: Renaming | undefined, field?: string) =>
    renaming && {
      title: texts.rename,
      onDoubleClick: () => onEdit({ table: table.key, ...(field && { field }) }),
      onKeyDown: ({ key }: KeyboardEvent) => {
        if (key === "F2") onEdit({ table: table.key, ...(field && { field }) });
      },
    };
  const isOut = pickable !== undefined && !pickable.includes(table.key);
  const isSelected = (selection: Selection) =>
    JSON.stringify(selected) === JSON.stringify(selection);
  const own: Selection = { kind: "table", table: table.key };
  const isLinked = (field?: string) =>
    linked.includes(lineOf(table.key, field)) ? " dg-tied" : "";
  // On every side: the links change sides when the tables move.
  const ties = (field: string, sides: Side[]) =>
    tied.includes(field) &&
    sides.map((side) => (
      <Handle
        key={side}
        id={tie(side, field)}
        type="source"
        position={POSITIONS[side]}
        isConnectable={false}
      />
    ));
  return (
    // Its lines are the buttons: only the arrows are heard here.
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions
    <div
      ref={frame}
      // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- only the name of the table
      role="group"
      aria-label={table.label}
      className={`dg-table dg-${table.tone}${table.dotted ? " dg-dotted" : ""}${chosen ? " dg-chosen" : ""}${isOut ? " dg-out" : ""}`}
      onKeyDown={onArrow}
      // Also what the key of the menu does.
      onContextMenu={(event) => {
        const { target } = event;
        // What is typed has the menu of the browser, to paste.
        if (!(target instanceof Element) || target.closest("input")) return;
        const line = target.closest<HTMLElement>("[data-line]")?.dataset["line"] ?? "";
        const field = table.fields.find(({ key }) => line === `field ${key}`);
        onMenu(field ? { kind: "field", table: table.key, field: field.key } : own, event);
      }}
    >
      <div className="dg-line">
        {table.renaming && isEdited() ? (
          <span className="dg-title">
            <NameInput {...table.renaming} back={back("title")} />
          </span>
        ) : (
          <button
            type="button"
            data-line="title"
            className={`dg-title${isLinked()}`}
            aria-label={table.label}
            aria-describedby={HELP}
            aria-pressed={isSelected(own)}
            aria-disabled={isOut || undefined}
            onClick={(event) => onChoose(own, event)}
            {...named(table.renaming)}
          >
            {table.title}
          </button>
        )}
        {ties("", ["left", "right"])}
      </div>
      {table.fields.map(({ key, label, detail, mark, searched, added, renaming }) => {
        const selection: Selection = { kind: "field", table: table.key, field: key };
        return (
          <div key={key} className="dg-line">
            {renaming && isEdited(key) ? (
              <span className="dg-field">
                <NameInput {...renaming} back={back(`field ${key}`)} />
              </span>
            ) : (
              <button
                type="button"
                data-line={`field ${key}`}
                className={`dg-field${added ? " dg-added" : ""}${isLinked(key)}`}
                tabIndex={-1}
                aria-pressed={isSelected(selection)}
                aria-disabled={isOut || undefined}
                onClick={(event) => onChoose(selection, event)}
                {...named(renaming, key)}
                title={renaming ? `${label} – ${texts.rename}` : label}
              >
                <span className="dg-name">{label}</span> <span className="dg-detail">{detail}</span>
                {searched && (
                  <span className="dg-searched">
                    <Icon name="search" size={13} />
                    <span className="visually-hidden"> {searched}</span>
                  </span>
                )}
                {mark && (
                  <>
                    {" "}
                    <span className="dg-mark">{mark}</span>
                  </>
                )}
              </button>
            )}
            {ties(key, ["left", "right"])}
          </div>
        );
      })}
      {table.adding && isEdited(null) && (
        <div className="dg-line">
          <span className="dg-field">
            <NameInput label={texts.fieldName} name="" back={back("add")} />
          </span>
        </div>
      )}
      {table.adding && (
        <div className="dg-line">
          <button
            type="button"
            data-line="add"
            className="dg-field dg-add"
            tabIndex={-1}
            aria-label={table.adding}
            title={table.adding}
            aria-disabled={pickable !== undefined || undefined}
            onClick={() => onEdit({ table: table.key, field: null })}
          >
            +
          </button>
        </div>
      )}
      {ties("", ["top", "bottom"])}
    </div>
  );
}

function Link(props: EdgeProps<LinkEdge>) {
  const { id, data, sourceX, sourceY, sourcePosition, targetX, targetY, targetPosition } = props;
  const [path, labelX, labelY] = data!.round
    ? getSmoothStepPath({ ...props, borderRadius: 10, offset: 24 })
    : getBezierPath(props);
  const { note, dashed } = data!.link;
  const [start, end] = data!.link.ends;
  return (
    <>
      <BaseEdge
        id={id}
        path={path}
        interactionWidth={24}
        {...(dashed && { className: "dg-dashed" })}
      />
      {note && <Note text={note} x={labelX} y={labelY} />}
      <End text={start} x={sourceX} y={sourceY} side={sourcePosition} below={sourceY > targetY} />
      <End text={end} x={targetX} y={targetY} side={targetPosition} below={targetY > sourceY} />
    </>
  );
}

/** In the middle of a line, on several ones: two tables can be close to each other. */
function Note({ text, x, y }: { text: string; x: number; y: number }) {
  const lines = linesOf(text, NOTE);
  return (
    <text aria-hidden="true" className="dg-end" textAnchor="middle">
      {lines.map((line, index) => (
        <tspan key={index} x={x} y={y + 4 + (index - (lines.length - 1) / 2) * 15}>
          {line}{" "}
        </tspan>
      ))}
    </text>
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
