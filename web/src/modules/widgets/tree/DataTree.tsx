import { type KeyboardEvent, useEffect, useId, useRef, useState } from "react";
import type { WidgetObject } from "../../../api/types/WidgetObject.ts";
import { t } from "../../../i18n/index.ts";
import { Icon } from "../../../ui/Icon.tsx";
import { childrenOf, keyOf, matchIn, type Node, search, type Way } from "./paths.ts";
import "./tree.css";

/** More than anyone reads: the search is then more precise. */
const MOST = 100;

interface Props {
  /** What it chooses, for those who do not see it. */
  label: string;
  objects: WidgetObject[];
  /** The record of the screen, or every type of record. */
  roots: Node[];
  value: Way | null;
  onChoose: (node: Node) => void;
  /** Whether something may be chosen. It can be opened anyway. */
  canChoose?: (node: Node) => boolean;
  /** Those that are left out, with all that they lead to. */
  leaveOut?: (node: Node) => boolean;
}

interface Line {
  node: Node;
  level: number;
  open: boolean;
  /** Whether something is related to it. */
  opens: boolean;
}

/**
 * Chooses records from what is related to those of a screen, as deep as they go. A branch is only
 * read when it is opened.
 */
export function DataTree({
  label,
  objects,
  roots,
  value,
  onChoose,
  canChoose = () => true,
  leaveOut = () => false,
}: Props) {
  const id = useId();
  const [text, setText] = useState("");
  // With what leads to the choice.
  const [opened, setOpened] = useState(
    () => new Set([...roots.slice(0, 1).map(keyOf), ...(value ? above(value) : [])]),
  );
  const [active, setActive] = useState(value ? keyOf(value) : null);
  const list = useRef<HTMLUListElement>(null);
  const moving = useRef(false);

  const inside = (node: Node) => childrenOf(objects, node).filter((one) => !one.archived && !leaveOut(one));
  const searching = text.trim() !== "";
  const matches = searching ? search(objects, roots, text).filter((one) => !leaveOut(one)) : [];
  const wanted = new Set(matches.slice(0, MOST).map(keyOf));
  const leading = new Set(matches.slice(0, MOST).flatMap(above));

  const lines: Line[] = [];
  const add = (node: Node, level: number) => {
    const key = keyOf(node);
    if (searching && !wanted.has(key) && !leading.has(key)) return;
    const children = inside(node);
    const open = children.length > 0 && (searching ? leading.has(key) : opened.has(key));
    lines.push({ node, level, open, opens: children.length > 0 });
    if (open) for (const child of children) add(child, level + 1);
  };
  for (const root of roots) add(root, 1);

  const reached = lines.find(({ node }) => keyOf(node) === active) ?? lines[0];
  const chosen = value && keyOf(value);

  useEffect(() => {
    if (!moving.current) return;
    moving.current = false;
    list.current?.querySelector<HTMLElement>("[tabindex='0']")?.focus();
  });

  const goTo = (line: Line | undefined) => {
    if (!line) return;
    moving.current = true;
    setActive(keyOf(line.node));
  };
  const toggle = ({ node, open }: Line) => {
    const next = new Set(opened);
    if (open) next.delete(keyOf(node));
    else next.add(keyOf(node));
    setOpened(next);
  };
  const choose = ({ node }: Line) => {
    setActive(keyOf(node));
    if (canChoose(node)) onChoose(node);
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
        aria-label={t.arrange.filter}
        placeholder={t.arrange.filter}
        aria-controls={id}
        value={text}
        onChange={({ target }) => setText(target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter") event.preventDefault();
          if (event.key !== "ArrowDown") return;
          event.preventDefault();
          goTo(reached);
        }}
      />
      <output className="pg-help">
        {searching &&
          (matches.length > 0 ? t.arrange.ways(matches.length) : t.arrange.noObject)}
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
              aria-disabled={canChoose(node) ? undefined : true}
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
                <Marked label={node.label} search={text} />
              </span>{" "}
              <span className="pg-detail">{detailOf(node, roots)}</span>
            </li>
          );
        })}
      </ul>
    </div>
  );
}

/** Keys of all that leads to it, from the root. */
const above = ({ from, path }: Way) =>
  path.map((_, length) => keyOf({ from, path: path.slice(0, length) }));

function detailOf({ path, many }: Node, roots: Node[]) {
  const alone = path.length === 0 && roots.length === 1;
  if (alone && !many) return t.arrange.thisRecord;
  return many ? t.arrange.several : t.arrange.single;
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
