import { type KeyboardEvent, type ReactNode, useEffect, useId, useRef } from "react";
import type { MenuItem } from "./types.ts";

/** Between the menu and the edge of the window. */
const EDGE = 8;

interface Props {
  /** What it is about, above the items. */
  title: string;
  items: MenuItem[];
  note?: ReactNode;
  /** In the window. */
  x: number;
  y: number;
  /** `chosen`: one of its items was. */
  onClose: (chosen: boolean) => void;
}

/** What can be done with something, where it was clicked. */
export function Menu({ title, items, note, x, y, onClose }: Props) {
  const menu = useRef<HTMLDivElement>(null);
  const name = useId();
  const told = useId();
  const close = useRef(onClose);
  useEffect(() => {
    close.current = onClose;
  });
  useEffect(() => {
    const element = menu.current!;
    // Above everything, wherever the diagram is. Not closed by the browser: on some systems the
    // button that opens it is still down.
    element.showPopover();
    const { width, height } = element.getBoundingClientRect();
    const within = (at: number, size: number, room: number) =>
      `${Math.max(EDGE, Math.min(at, room - size - EDGE))}px`;
    element.style.left = within(x, width, window.innerWidth);
    element.style.top = within(y, height, window.innerHeight);
    (element.querySelector("button") ?? element).focus({ preventScroll: true });
  }, [x, y]);
  useEffect(() => {
    const away = () => close.current(false);
    const outside = ({ target }: Event) => {
      if (!menu.current!.contains(target as globalThis.Node)) away();
    };
    document.addEventListener("pointerdown", outside, true);
    document.addEventListener("wheel", outside, true);
    window.addEventListener("resize", away);
    window.addEventListener("blur", away);
    return () => {
      document.removeEventListener("pointerdown", outside, true);
      document.removeEventListener("wheel", outside, true);
      window.removeEventListener("resize", away);
      window.removeEventListener("blur", away);
    };
  }, []);

  function onKeyDown(event: KeyboardEvent) {
    event.stopPropagation();
    if (event.key === "Escape" || event.key === "Tab") {
      event.preventDefault();
      onClose(false);
      return;
    }
    const buttons = [...menu.current!.querySelectorAll("button")];
    const now = buttons.indexOf(document.activeElement as HTMLButtonElement);
    const next = { ArrowDown: now + 1, ArrowUp: now - 1, Home: 0, End: -1 }[event.key];
    if (next === undefined) return;
    event.preventDefault();
    buttons.at(next % buttons.length)?.focus();
  }
  return (
    <div
      ref={menu}
      popover="manual"
      className="dg-menu"
      role="menu"
      tabIndex={-1}
      aria-labelledby={name}
      aria-describedby={note ? told : undefined}
      onKeyDown={onKeyDown}
      onContextMenu={(event) => event.preventDefault()}
    >
      <p id={name} role="presentation" className="dg-menu-title">
        {title}
      </p>
      {items.map(({ key, label, danger, onSelect }) => (
        <button
          key={key}
          type="button"
          role="menuitem"
          tabIndex={-1}
          className={danger ? "dg-danger" : undefined}
          onClick={() => {
            onClose(true);
            onSelect();
          }}
        >
          {label}
        </button>
      ))}
      {note && (
        <p id={told} role="presentation" className="dg-menu-note">
          {note}
        </p>
      )}
    </div>
  );
}
