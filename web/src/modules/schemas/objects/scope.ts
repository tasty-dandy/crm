import { createContext, type ReactNode, useContext, useEffect, useState } from "react";
import { useLocation, useNavigate } from "react-router";
import type { Scope } from "./model.ts";
import type { Place } from "./place.ts";

/** What the next grid tells when it opens. */
export interface Arrival {
  /** What was just done. */
  notice?: string;
  /** The value just added, to find it in its list. */
  added?: string;
  /** Asked from the diagram: whether to delete what is opened. */
  deleting?: true;
  /** Asked from the list on the left: shows all the diagram again. */
  opening?: true;
  /**
   * A field that was not saved when a norm was made for it, or when its module was told to need
   * others: where it is, and what was typed.
   */
  typing?: {
    /** That of the field. */
    object: string;
    place: Place;
    draft: { norm: string | null };
    /** Whether something would be lost without it. */
    changed: boolean;
  };
}

/** An object to point at in the diagram. */
export interface Picking {
  /** Those that can be, as fields name them. */
  targets: string[];
  onPick: (target: string) => void;
}

/** The object on the screen, for its grids. */
export const CurrentObject = createContext<{
  scope: Scope;
  arrival: Arrival;
  open: (place: Place) => void;
  /** `null`: gives up what was being chosen. */
  pick: (picking: Picking | null) => void;
  /**
   * The fields are those of an event, that no record has: no type that needs a table, nothing to
   * count or to archive. `lock`: why they cannot be changed.
   */
  event?: { lock: ReactNode };
} | null>(null);

export function useObject() {
  const context = useContext(CurrentObject);
  if (!context) throw new Error("useObject is only available inside an object");
  return context;
}

/** Whether someone asks to delete what is in the grid: here, or from the diagram. */
export function useDeleting() {
  const { state, key, pathname, search } = useLocation();
  const navigate = useNavigate();
  const [deleting, setDeleting] = useState(false);
  const asked = Boolean((state as Arrival | null)?.deleting);
  const [answered, setAnswered] = useState("");
  if (asked && answered !== key) {
    setAnswered(key);
    setDeleting(true);
  }
  useEffect(() => {
    if (!asked) return;
    // Only once: not again when the page is loaded again, or when someone comes back to it.
    void navigate(pathname + search, { replace: true, state: null });
    // oxlint-disable-next-line react/exhaustive-deps -- once for each time it is asked
  }, [key]);
  return [deleting, setDeleting] as const;
}
