import { type KeyboardEvent, useEffect, useId, useRef, useState } from "react";
import { Icon } from "./Icon.tsx";
import { matchIn } from "./matching.ts";
import "./tree.css";

/** More than anyone reads: the search is then more precise. */
const MOST = 100;

interface Props<Node> {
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
}: Props<Node>) {
  const id = useId();
  const [opened, setOpened] = useState(() => new Set(startsOpen));
  const [active, setActive] = useState(chosen);
  const list = useRef<HTMLUListElement>(null);
  const moving = useRef(false);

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
    if (canChoose(node)) onChoose(node);
    else if (isFolder(node) && opens && !searching) toggle(line);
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

  return (
    <div className="tree-choice">
      <input
        type="search"
        className="pg-input"
        aria-label={searchLabel}
        placeholder={searchLabel}
        aria-controls={id}
        value={text}
        onChange={({ target }) => onSearch(target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter") event.preventDefault();
          if (event.key !== "ArrowDown") return;
          event.preventDefault();
          goTo(reached);
        }}
      />
      <output className="pg-help">
        {searching && toldOf(matches.length)}
      </output>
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
    </div>
  );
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
