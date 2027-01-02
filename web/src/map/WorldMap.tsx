import type { Map as MapLibre } from "maplibre-gl";
import { useEffect, useRef, useState } from "react";
import { t } from "../i18n/index.ts";
import { Loading } from "../ui/controls.tsx";
import type * as Cells from "./cells.ts";
import type { Box } from "./places.ts";
import type * as View from "./view.ts";
import "./map.css";

/** What draws on the map. Loaded with it. */
export type Tools = typeof Cells & Pick<typeof View, "boxOf" | "UNDER">;

const load = () => Promise.all([import("./view.ts"), import("./cells.ts")]);

/**
 * A map of the world. `onReady` is called once, when something can be drawn on it; what it gives
 * back is called when the map goes. The map never opens again by itself when `box` changes.
 */
export function WorldMap({
  label,
  box,
  onReady,
  className = "",
}: {
  label: string;
  box: Box;
  onReady: (map: MapLibre, tools: Tools) => void | (() => void);
  className?: string;
}) {
  const place = useRef<HTMLDivElement>(null);
  const [state, setState] = useState<"waiting" | "ready" | Error>("waiting");
  const first = useRef({ label, box, onReady });
  useEffect(() => {
    const { label: name, box: opened, onReady: ready } = first.current;
    let map: MapLibre | undefined;
    let leave: void | (() => void);
    let gone = false;
    load().then(
      ([view, cells]) => {
        if (gone || !place.current) return;
        try {
          map = view.createMap(place.current, opened, { label: name, ...t.territories.map });
        } catch (error) {
          // The browser draws nothing of the kind.
          setState(error as Error);
          return;
        }
        const made = map;
        made.once("load", () => {
          if (gone) return;
          leave = ready(made, { ...cells, boxOf: view.boxOf, UNDER: view.UNDER });
          setState("ready");
        });
      },
      (error: Error) => !gone && setState(error),
    );
    return () => {
      gone = true;
      leave?.();
      map?.remove();
    };
  }, []);
  return (
    <div className={`world-map ${className}`} data-state={state instanceof Error ? "failed" : state}>
      <div ref={place} className="world-map-view" />
      {state === "waiting" && <Loading />}
      {state instanceof Error && (
        <p role="alert" className="banner alert">
          {t.territories.map.failed}
        </p>
      )}
    </div>
  );
}
