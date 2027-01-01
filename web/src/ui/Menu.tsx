import { type KeyboardEvent, type ReactNode, useEffect, useId, useRef } from "react";
import { Icon } from "./Icon.tsx";
import "./menu.css";

export interface MenuItem {
  key: string;
  label: string;
  danger?: boolean;
  /** One to check: the menu stays open. */
  checked?: boolean;
  disabled?: boolean;
  onSelect: () => void;
}

/** Where a menu opens: the pointer or, with the keyboard, what has the focus. */
export function placeFor({ clientX, clientY }: { clientX: number; clientY: number }, element: Element | null) {
  // With the keyboard, the place is not always told.
  const box = clientX || clientY ? null : element?.getBoundingClientRect();
  return box ? { x: box.left + EDGE, y: box.bottom } : { x: clientX, y: clientY };
}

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

/** What can be done with something, or what is in it, where it was clicked. */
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
      if (menu.current!.contains(target as globalThis.Node)) return;
      // The button that opened it closes it by itself.
      if (target instanceof Element && target.closest("[aria-haspopup=menu][aria-expanded=true]")) return;
      away();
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
      className="context-menu"
      role="menu"
      tabIndex={-1}
      aria-labelledby={name}
      aria-describedby={note ? told : undefined}
      onKeyDown={onKeyDown}
      onContextMenu={(event) => event.preventDefault()}
    >
      <p id={name} role="presentation" className="context-menu-title">
        {title}
      </p>
      {items.map(({ key, label, danger, checked, disabled, onSelect }) => (
        <button
          key={key}
          type="button"
          role={checked === undefined ? "menuitem" : "menuitemcheckbox"}
          aria-checked={checked}
          aria-disabled={disabled || undefined}
          tabIndex={-1}
          className={danger ? "danger" : undefined}
          onClick={() => {
            if (disabled) return;
            if (checked === undefined) onClose(true);
            onSelect();
          }}
        >
          {checked !== undefined && (
            <span className="context-menu-check">{checked && <Icon name="check" size={16} />}</span>
          )}
          {label}
        </button>
      ))}
      {note && (
        <p id={told} role="presentation" className="context-menu-note">
          {note}
        </p>
      )}
    </div>
  );
}
