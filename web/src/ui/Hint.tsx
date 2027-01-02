import { type RefObject, useEffect, useRef } from "react";
import "./hint.css";

/** How long the pointer stays still before it is told, in milliseconds. */
const STILL = 2000;
/** Between the text and the edge of the window. */
const EDGE = 8;

interface Props {
  /** For the `aria-describedby` of what it is about. */
  id: string;
  text: string;
  /** What it is about. */
  about: RefObject<HTMLElement | null>;
}

/**
 * What something is for, told under it once the pointer has stayed still on it, or the keyboard has
 * stopped there.
 */
export function Hint({ id, text, about }: Props) {
  const hint = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const target = about.current!;
    const element = hint.current!;
    let timer: number | undefined;
    const isShown = () => element.matches(":popover-open");
    const show = () => {
      const box = target.getBoundingClientRect();
      element.showPopover();
      const { width, height } = element.getBoundingClientRect();
      const left = Math.min(box.left, window.innerWidth - width - EDGE);
      const isRoomUnder = box.bottom + height + EDGE <= window.innerHeight;
      element.style.left = `${Math.max(EDGE, left)}px`;
      element.style.top = `${isRoomUnder ? box.bottom + 4 : Math.max(EDGE, box.top - height - 4)}px`;
    };
    const wait = () => {
      clearTimeout(timer);
      timer = window.setTimeout(show, STILL);
    };
    const hide = () => {
      clearTimeout(timer);
      if (isShown()) element.hidePopover();
    };
    // A finger does not stay above anything.
    const moved = (event: globalThis.PointerEvent) => {
      if (event.pointerType !== "touch" && !isShown()) wait();
    };
    const focused = () => {
      if (target.matches(":focus-visible")) wait();
    };
    const typed = ({ key }: KeyboardEvent) => {
      if (key === "Escape") hide();
    };
    target.addEventListener("pointerenter", moved);
    target.addEventListener("pointermove", moved);
    target.addEventListener("pointerleave", hide);
    target.addEventListener("pointerdown", hide);
    target.addEventListener("focus", focused);
    target.addEventListener("blur", hide);
    document.addEventListener("keydown", typed);
    // It would stay where its line no longer is.
    window.addEventListener("scroll", hide, true);
    window.addEventListener("resize", hide);
    return () => {
      hide();
      target.removeEventListener("pointerenter", moved);
      target.removeEventListener("pointermove", moved);
      target.removeEventListener("pointerleave", hide);
      target.removeEventListener("pointerdown", hide);
      target.removeEventListener("focus", focused);
      target.removeEventListener("blur", hide);
      document.removeEventListener("keydown", typed);
      window.removeEventListener("scroll", hide, true);
      window.removeEventListener("resize", hide);
    };
  }, [about]);
  return (
    <div ref={hint} id={id} role="tooltip" popover="manual" className="hint">
      {text}
    </div>
  );
}
