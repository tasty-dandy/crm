import { createContext, type ReactNode, useContext } from "react";
import type { Scope } from "./model.ts";
import type { Place } from "./place.ts";

/** What the next grid tells when it opens. */
export interface Arrival {
  /** What was just done. */
  notice?: string;
  /** The value just added, to find it in its list. */
  added?: string;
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
