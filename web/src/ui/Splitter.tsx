import { type PointerEvent, useState } from "react";

interface Limits {
  /** In pixels. */
  usual: number;
  min: number;
  max: number;
}

/** The width of a panel that a `Splitter` changes. This browser remembers it. */
export function useWidth(key: string, { usual, min, max }: Limits) {
  const [width, setWidth] = useState(() => {
    const stored = Number(localStorage.getItem(key));
    return stored >= min && stored <= max ? stored : usual;
  });
  const change = (asked: number) => {
    const next = Math.round(Math.min(max, Math.max(min, asked)));
    setWidth(next);
    localStorage.setItem(key, `${next}`);
  };
  return { width, min, max, change, reset: () => change(usual) };
}

const STEP = 20;

interface Props extends Omit<ReturnType<typeof useWidth>, "reset"> {
  label: string;
  reset: () => void;
}

/** On the left edge of a panel, placed as a child of it: drag it, use the arrows, or double click. */
export function Splitter({ label, width, min, max, change, reset }: Props) {
  /** Where it was taken, and the width that the panel really had. */
  const [taken, setTaken] = useState<{ x: number; width: number } | null>(null);
  const shown = (bar: Element) => bar.parentElement!.getBoundingClientRect().width;
  const release = () => setTaken(null);
  return (
    // A separator that takes the focus is a control: https://www.w3.org/WAI/ARIA/apg/patterns/windowsplitter/
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions
    <div
      // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role
      role="separator"
      // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex
      tabIndex={0}
      className={`splitter${taken ? " taken" : ""}`}
      aria-label={label}
      title={label}
      aria-orientation="vertical"
      aria-valuenow={width}
      aria-valuemin={min}
      aria-valuemax={max}
      onPointerDown={(event: PointerEvent<HTMLDivElement>) => {
        if (event.button !== 0) return;
        event.currentTarget.setPointerCapture(event.pointerId);
        setTaken({ x: event.clientX, width: shown(event.currentTarget) });
      }}
      onPointerMove={({ clientX }) => {
        if (taken && clientX !== taken.x) change(taken.width + taken.x - clientX);
      }}
      onPointerUp={release}
      onPointerCancel={release}
      onDoubleClick={reset}
      onKeyDown={(event) => {
        const step = { ArrowLeft: STEP, ArrowRight: -STEP }[event.key];
        if (!step) return;
        event.preventDefault();
        change(shown(event.currentTarget) + step);
      }}
    />
  );
}
