/** Ctrl+Z and Ctrl+R, or Cmd on a Mac, on a screen where nothing is saved before « Enregistrer ». */
import { useEffect, useRef, useState } from "react";
import { askedBy, type History, NOTHING, recorded, stepped, undoesAlone, writtenIn } from "./history.ts";

interface Undoing<T> {
  /** What could already be undone, for whoever comes back. */
  start: () => History<T>;
  /** All that « Enregistrer » would send. */
  now: T;
  /** Shows what was there. */
  onStep: (moment: T, way: "undo" | "redo") => void;
  onNothing: (way: "undo" | "redo") => void;
  /** Nothing moves while it is being saved. */
  isBusy: boolean;
  /** Nothing can be changed: the keys do what they do elsewhere. */
  isOff?: boolean;
  /** What is typed is not in `now` yet: the field undoes by itself. */
  isApart?: boolean;
}

export function useUndoing<T>(asked: Undoing<T>) {
  const { start, now, onStep, onNothing, isBusy, isOff = false, isApart = false } = asked;
  const [changes, setChanges] = useState(start);
  /** Different after each step: a field that keeps what is typed is to be made again. */
  const [turns, setTurns] = useState(0);
  /** The field where the last change was written. */
  const written = useRef<Element | null>(null);

  const step = (way: "undo" | "redo") => {
    const next = stepped(changes, now, way);
    if (!next) return onNothing(way);
    setChanges(next.history);
    setTurns((before) => before + 1);
    written.current = null;
    onStep(next.moment, way);
  };
  useEffect(() => {
    if (isOff) return;
    const onKeyDown = (event: KeyboardEvent) => {
      const way = askedBy(event);
      if (!way || event.defaultPrevented || document.querySelector("dialog[open]")) return;
      const field = document.activeElement;
      const alone = undoesAlone(field) || (isApart && writtenIn(field) !== null);
      // Reloading by mistake would lose the work, even from a field that undoes by itself.
      if (!alone || event.key.toLowerCase() === "r") event.preventDefault();
      if (!alone && !isBusy) step(way);
    };
    addEventListener("keydown", onKeyDown);
    return () => removeEventListener("keydown", onKeyDown);
  });

  return {
    changes,
    turns,
    /** Before each change. */
    remember: () => {
      const field = writtenIn(document.activeElement);
      if (field === null || field !== written.current) setChanges((before) => recorded(before, now));
      written.current = field;
    },
    /** Once it is saved. */
    forget: () => {
      setChanges(NOTHING);
      written.current = null;
    },
  };
}
