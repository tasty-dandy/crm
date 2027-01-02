import {
  type InputHTMLAttributes,
  type KeyboardEvent,
  type ReactNode,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { Icon } from "./Icon.tsx";
import { matchIn } from "./matching.ts";
import "./tree.css";

/** More than anyone reads: the search is then more precise. */
const MOST = 100;
/** In pixels: of what unfolds, from its field, and from the edge of the screen. */
const HIGHEST = 380;
const GAP = 4;
const EDGE = 12;

export interface TreeProps<Node> {
  /** What it chooses, for those who do not see it. */
  label: string;
  searchLabel: string;
  /** What is looked for. */
  search: string;
  onSearch: (search: string) => void;
  roots: Node[];
  keyOf: (node: Node) => string;
  labelOf: (node: Node) => string;
  detailOf?: (node: Node) => string;
  /** Only asked when it is open. */
  childrenOf: (node: Node) => Node[];
  /** Keys of all that leads to it, from the root. */
  aboveOf: (node: Node) => string[];
  /** All that has what is looked for. */
  find: (search: string) => Node[];
  /** What is told under the search. */
  toldOf: (count: number) => string;
  /** Keys of those that are open at first. */
  startsOpen: string[];
  /** Its key. */
  chosen: string | null;
  onChoose: (node: Node) => void;
  /** Whether something may be chosen. It can be opened anyway. */
  canChoose?: (node: Node) => boolean;
  /** Only there to hold the others: choosing it opens or closes it. */
  isFolder?: (node: Node) => boolean;
  /** Folds the tree under the search, as a list to choose from: see `TreeSelect`. */
  folded?: Folded;
}

interface Folded {
  /** What is chosen, as the field tells it while the tree is folded. */
  shown: string;
  /** What goes with the field: its id, its error. */
  attributes: InputHTMLAttributes<HTMLInputElement>;
  /** Under the tree, when there is something more to do than to choose. */
  foot?: ReactNode;
}

interface Line<Node> {
  node: Node;
  level: number;
  open: boolean;
  /** Whether something is in it. */
  opens: boolean;
}

/** Chooses something in a tree, with a search, the mouse or the keyboard. */
export function Tree<Node>({
  label,
  searchLabel,
  search: text,
  onSearch,
  roots,
  keyOf,
  labelOf,
  detailOf,
  childrenOf,
  aboveOf,
  find,
  toldOf,
  startsOpen,
  chosen,
  onChoose,
  canChoose = () => true,
  isFolder = () => false,
  folded,
}: TreeProps<Node>) {
  const id = useId();
  const [opened, setOpened] = useState(() => new Set(startsOpen));
  const [active, setActive] = useState(chosen);
  const list = useRef<HTMLUListElement>(null);
  const moving = useRef(false);
  const field = useRef<HTMLInputElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const [unfolded, setUnfolded] = useState(false);
  const isShown = !folded || unfolded;
  usePlace(field, panel, !!folded && unfolded);

  const unfold = (search: string) => {
    setUnfolded(true);
    onSearch(search);
  };
  const fold = () => {
    setUnfolded(false);
    onSearch("");
  };

  const searching = text.trim() !== "";
  const matches = searching ? find(text) : [];
  const wanted = new Set(matches.slice(0, MOST).map(keyOf));
  const leading = new Set(matches.slice(0, MOST).flatMap(aboveOf));

  const lines: Line<Node>[] = [];
  const add = (node: Node, level: number) => {
    const key = keyOf(node);
    if (searching && !wanted.has(key) && !leading.has(key)) return;
    const children = childrenOf(node);
    const open = children.length > 0 && (searching ? leading.has(key) : opened.has(key));
    lines.push({ node, level, open, opens: children.length > 0 });
    if (open) for (const child of children) add(child, level + 1);
  };
  for (const root of roots) add(root, 1);

  const reached = lines.find(({ node }) => keyOf(node) === active) ?? lines[0];

  useEffect(() => {
    if (!moving.current) return;
    moving.current = false;
    list.current?.querySelector<HTMLElement>("[tabindex='0']")?.focus();
  });

  const goTo = (line: Line<Node> | undefined) => {
    if (!line) return;
    moving.current = true;
    setActive(keyOf(line.node));
  };
  const toggle = ({ node, open }: Line<Node>) => {
    const next = new Set(opened);
    if (open) next.delete(keyOf(node));
    else next.add(keyOf(node));
    setOpened(next);
  };
  const choose = (line: Line<Node>) => {
    const { node, opens } = line;
    setActive(keyOf(node));
    if (canChoose(node)) {
      onChoose(node);
      if (!folded) return;
      fold();
      field.current?.focus();
    } else if (isFolder(node) && opens && !searching) toggle(line);
  };

  function onKeyDown(event: KeyboardEvent) {
    if (!reached) return;
    const index = lines.indexOf(reached);
    const act: Record<string, () => void> = {
      ArrowDown: () => goTo(lines[index + 1]),
      ArrowUp: () => goTo(lines[index - 1]),
      Home: () => goTo(lines[0]),
      End: () => goTo(lines.at(-1)),
      ArrowRight: () => {
        if (reached.open) goTo(lines[index + 1]);
        else if (reached.opens && !searching) toggle(reached);
      },
      ArrowLeft: () => {
        if (reached.open && !searching) toggle(reached);
        else goTo(lines.slice(0, index).findLast(({ level }) => level < reached.level));
      },
      Enter: () => choose(reached),
      " ": () => choose(reached),
    };
    const found = act[event.key];
    if (!found) return;
    // Enter would send the form around.
    event.preventDefault();
    found();
  }

  const input = (
    <input
      {...folded?.attributes}
      ref={field}
      type={folded ? "text" : "search"}
      className={folded ? undefined : "pg-input"}
      aria-label={folded ? undefined : searchLabel}
      placeholder={(unfolded && folded?.shown) || searchLabel}
      aria-controls={isShown ? id : undefined}
      {...(folded && {
        role: "combobox",
        "aria-haspopup": "tree",
        "aria-expanded": unfolded,
        autoComplete: "off",
        onClick: () => !unfolded && unfold(""),
        // What is typed then takes the place of what is chosen.
        onFocus: ({ target }) => !unfolded && target.select(),
      })}
      value={isShown ? text : folded.shown}
      onChange={({ target }) => (folded ? unfold(target.value) : onSearch(target.value))}
      onKeyDown={(event) => {
        if (event.key === "Enter") event.preventDefault();
        if (event.key !== "ArrowDown") return;
        event.preventDefault();
        if (isShown) goTo(reached);
        else unfold("");
      }}
    />
  );
  const told = <output className="pg-help">{searching && toldOf(matches.length)}</output>;
  const tree = (
      <ul ref={list} id={id} role="tree" aria-label={label} onKeyDown={onKeyDown}>
        {lines.map((line) => {
          const { node, level, open, opens } = line;
          const key = keyOf(node);
          return (
            // The whole tree answers to the keyboard.
            // oxlint-disable-next-line jsx-a11y/click-events-have-key-events
            <li
              key={key}
              role="treeitem"
              aria-level={level}
              aria-expanded={opens ? open : undefined}
              aria-selected={key === chosen}
              aria-disabled={canChoose(node) || isFolder(node) ? undefined : true}
              className={`tree-level-${Math.min(level, 4)}`}
              tabIndex={line === reached ? 0 : -1}
              onClick={() => choose(line)}
              onFocus={() => setActive(key)}
            >
              <span
                className="tree-arrow"
                aria-hidden="true"
                onClick={(event) => {
                  event.stopPropagation();
                  setActive(key);
                  if (opens && !searching) toggle(line);
                }}
              >
                {opens && <Icon name={open ? "down" : "right"} size={16} />}
              </span>
              <span className="tree-name">
                <Marked label={labelOf(node)} search={text} />
              </span>
              {detailOf && <> <span className="pg-detail">{detailOf(node)}</span></>}
            </li>
          );
        })}
      </ul>
  );
  if (!folded) {
    return (
      <div className="tree-choice">
        {input}
        {told}
        {tree}
      </div>
    );
  }
  return (
    // Only folds what its field and its tree unfold.
    // oxlint-disable-next-line jsx-a11y/no-static-element-interactions
    <div
      className="tree-select"
      onBlur={({ currentTarget, relatedTarget }) => {
        if (unfolded && !currentTarget.contains(relatedTarget)) fold();
      }}
      onKeyDown={(event) => {
        if (event.key !== "Escape" || !unfolded) return;
        // The window around stays.
        event.preventDefault();
        event.stopPropagation();
        fold();
        field.current?.focus();
      }}
    >
      {input}
      <Icon name="down" size={16} />
      {unfolded && (
        // Takes the focus, so that its scrollbar does not fold it.
        <div ref={panel} className="tree-choice tree-panel" tabIndex={-1}>
          {told}
          {tree}
          {folded.foot && <div className="tree-foot">{folded.foot}</div>}
        </div>
      )}
    </div>
  );
}

/** Keeps what unfolds against its field, over all the rest, on the side that has more room. */
function usePlace(
  field: { current: HTMLElement | null },
  panel: { current: HTMLElement | null },
  isOpen: boolean,
) {
  useLayoutEffect(() => {
    if (!isOpen) return;
    const place = () => {
      if (!field.current || !panel.current) return;
      const { top, bottom, left, width } = field.current.getBoundingClientRect();
      const [above, below] = [top - EDGE, window.innerHeight - bottom - EDGE];
      const isBelow = below >= Math.min(HIGHEST, above);
      Object.assign(panel.current.style, {
        left: `${left}px`,
        width: `${width}px`,
        top: isBelow ? `${bottom + GAP}px` : "auto",
        bottom: isBelow ? "auto" : `${window.innerHeight - top + GAP}px`,
        maxHeight: `${Math.min(HIGHEST, isBelow ? below : above)}px`,
      });
    };
    place();
    window.addEventListener("resize", place);
    // That of whatever holds the field too.
    window.addEventListener("scroll", place, true);
    return () => {
      window.removeEventListener("resize", place);
      window.removeEventListener("scroll", place, true);
    };
  }, [field, panel, isOpen]);
}

function Marked({ label, search: text }: { label: string; search: string }) {
  const found = matchIn(label, text);
  if (!found) return label;
  const letters = [...label];
  const [start, end] = found;
  return (
    <>
      {letters.slice(0, start).join("")}
      <mark>{letters.slice(start, end).join("")}</mark>
      {letters.slice(end).join("")}
    </>
  );
}
