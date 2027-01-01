import { type DragEvent, useState } from "react";
import "./sorting.css";

/** The list once one of its items is between two others. `gap`: 0 is before the first one. */
export function moved<T>(list: T[], from: number, gap: number): T[] {
  // Where it is already.
  if (gap === from || gap === from + 1) return list;
  const next = list.toSpliced(from, 1);
  next.splice(gap > from ? gap - 1 : gap, 0, list[from]!);
  return next;
}

/**
 * Lets people drag the items of a list, side by side (`x`) or one below the other (`y`). It gives
 * the properties of each item. Only for the mouse: something else has to do the same otherwise.
 */
export function useSorting<T>(list: T[], onChange: (list: T[]) => void, axis: "x" | "y") {
  const [from, setFrom] = useState<number | null>(null);
  const [gap, setGap] = useState<number | null>(null);
  const over = () => {
    setFrom(null);
    setGap(null);
  };
  const gapAt = (event: DragEvent, index: number) => {
    const { left, top, width, height } = event.currentTarget.getBoundingClientRect();
    const isAfter =
      axis === "x" ? event.clientX > left + width / 2 : event.clientY > top + height / 2;
    return isAfter ? index + 1 : index;
  };
  const wouldMove = from !== null && gap !== null && gap !== from && gap !== from + 1;
  return (index: number) => ({
    draggable: true,
    "data-sorting": axis,
    // A single line, even between two items.
    "data-drop": !wouldMove
      ? undefined
      : gap === index
        ? "before"
        : gap === list.length && index === gap - 1
          ? "after"
          : undefined,
    onDragStart: (event: DragEvent) => {
      event.stopPropagation();
      event.dataTransfer.effectAllowed = "move";
      // Some browsers drag nothing without it.
      event.dataTransfer.setData("text/plain", "");
      setFrom(index);
    },
    onDragOver: (event: DragEvent) => {
      if (from === null) return;
      event.preventDefault();
      event.stopPropagation();
      setGap(gapAt(event, index));
    },
    onDrop: (event: DragEvent) => {
      if (from === null) return;
      event.preventDefault();
      event.stopPropagation();
      const next = moved(list, from, gapAt(event, index));
      over();
      if (next !== list) onChange(next);
    },
    onDragEnd: over,
  });
}
