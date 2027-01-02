import type { GeoJSONSource, Map as MapLibre } from "maplibre-gl";
import { useCallback, useEffect, useRef, useState } from "react";
import type { ZoneCells } from "../../api/types/ZoneCells.ts";
import type { ZoneContours } from "../../api/types/ZoneContours.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { messageOf } from "../../i18n/messages.ts";
import type { Box } from "../../map/places.ts";
import { type Tools, WorldMap } from "../../map/WorldMap.tsx";

/** Neighbours seldom have the same one. */
export const PASTELS = ["#b9c9f3", "#b5dcca", "#f2cd94", "#dcc4ec", "#f0bcbc", "#cfe0a0", "#b8e0ea"];
export const pastel = (number: number) => PASTELS[number % PASTELS.length]!;

/** Maps that show the same place: one follows the other. */
export class Together {
  #maps = new Set<MapLibre>();
  #moving = false;

  add(map: MapLibre): () => void {
    this.#maps.add(map);
    const follow = () => {
      if (this.#moving) return;
      this.#moving = true;
      for (const other of this.#maps) {
        if (other !== map) other.jumpTo({ center: map.getCenter(), zoom: map.getZoom() });
      }
      this.#moving = false;
    };
    map.on("move", follow);
    return () => this.#maps.delete(map);
  }

  /** All of them show it. */
  show(box: Box) {
    const [first] = this.#maps;
    first?.fitBounds(box, { padding: 60, maxZoom: 13, duration: 0 });
  }
}

const NOTHING = { type: "FeatureCollection" as const, features: [] };

interface Shown {
  number: number;
  label: string;
}

const named = (all: (Shown & { at: [number, number] })[]) => ({
  type: "FeatureCollection" as const,
  features: all.map(({ at, label }) => ({
    type: "Feature" as const,
    properties: { label },
    geometry: { type: "Point" as const, coordinates: at },
  })),
});

/** In the middle of the widest part. */
function middle(coordinates: [number, number][][][]): [number, number] {
  const boxes = coordinates.map(([ring = []]) => {
    const [xs, ys] = [ring.map(([x]) => x), ring.map(([, y]) => y)];
    return [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)] as Box;
  });
  const size = ([west, south, east, north]: Box) => (east - west) * (north - south);
  const [west, south, east, north] = boxes.reduce((best, one) => (size(one) > size(best) ? one : best));
  return [(west + east) / 2, (south + north) / 2];
}

/**
 * The zones of a file: as it draws them (`contours`), or as the cells that they become. `version`:
 * what the server tells changes with it. `marked`: numbers of those with a problem.
 */
export function ZoneMap({
  kind,
  file,
  version = "",
  box,
  label,
  together,
  marked = [],
}: {
  kind: "contours" | "cells";
  file: string;
  version?: string;
  box: Box;
  label: string;
  together?: Together;
  marked?: number[];
}) {
  const { api } = useTenant();
  const [note, setNote] = useState<string | null>(null);
  const redraw = useRef(() => {});
  const mark = useRef(() => {});
  const now = useRef({ api, marked });
  const marks = marked.join();
  useEffect(() => {
    now.current = { api, marked };
    mark.current();
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [api, marks]);
  useEffect(() => redraw.current(), [version]);
  const ready = useCallback(
    (map: MapLibre, tools: Tools) => {
      const leave = together?.add(map);
      map.addSource("zones", { type: "geojson", data: NOTHING });
      map.addSource("zone-names", { type: "geojson", data: NOTHING });
      map.addLayer(
        {
          id: "zones",
          type: "fill",
          source: "zones",
          paint: { "fill-color": ["get", "color"], "fill-opacity": 0.8 },
        },
        tools.UNDER,
      );
      map.addLayer(
        {
          id: "zones-border",
          type: "line",
          source: "zones",
          paint:
            kind === "cells"
              ? { "line-color": "#ffffff", "line-width": ["get", "border"] }
              : { "line-color": "#3c4663", "line-width": 1.2 },
        },
        tools.UNDER,
      );
      map.addLayer(
        {
          id: "zones-marked",
          type: "line",
          source: "zones",
          filter: ["in", ["get", "number"], ["literal", []]],
          paint: { "line-color": "#b3261e", "line-width": 2.5 },
        },
        tools.UNDER,
      );
      // Instead of those of the towns: both would hide each other.
      map.setLayoutProperty(tools.UNDER, "visibility", "none");
      map.addLayer({
        id: "zone-names",
        type: "symbol",
        source: "zone-names",
        layout: {
          "text-field": ["get", "label"],
          "text-font": ["Inter Variable"],
          "text-size": 13,
          "text-padding": 4,
        },
        paint: { "text-color": "#151b2e", "text-halo-color": "#ffffff", "text-halo-width": 1.6 },
      });
      const put = (source: string, data: Parameters<GeoJSONSource["setData"]>[0]) =>
        map.getSource<GeoJSONSource>(source)?.setData(data);
      let last = 0;
      const ask = <T,>(box: Box) => {
        const [west, south, east, north] = box.map(String) as [string, string, string, string];
        const query = new URLSearchParams({ west, south, east, north });
        return now.current.api<T>("GET", `/territories/zone-files/${file}/${kind}?${query}`);
      };
      const contours = async (sight: Box) => {
        const found = await ask<ZoneContours>(sight);
        return () => {
          put("zones", {
            type: "FeatureCollection",
            features: found.zones.map(({ number, coordinates }) => ({
              type: "Feature",
              properties: { number, color: pastel(number) },
              geometry: { type: "MultiPolygon", coordinates },
            })),
          });
          put("zone-names", named(found.zones.map((one) => ({ ...one, at: middle(one.coordinates) }))));
          setNote(found.more ? t.territories.zones.closer : null);
        };
      };
      const cells = async (sight: Box) => {
        const found = await ask<ZoneCells | null>(sight);
        return () => {
          if (!found) {
            setNote(t.territories.zones.notYet);
            return;
          }
          const of = new Map(found.zones.flatMap(({ number, cells: its }) => its.map((cell) => [cell, number])));
          const all = [...of.keys()];
          // Small ones would be nothing but their border.
          const border = all.length > 3000 ? 0 : all.length > 800 ? 0.4 : 1;
          put(
            "zones",
            tools.drawn(all, found.smallest, tools.finerFor(all.length), (cell) => {
              const number = of.get(cell)!;
              return { number, color: pastel(number), border };
            }),
          );
          put("zone-names", named(found.zones.map((one) => ({ ...one, at: tools.middleOf(one.cells) }))));
          setNote(t.territories.zones.ofLevel(String(found.level)));
        };
      };
      const draw = async () => {
        const turn = ++last;
        try {
          const show = await (kind === "cells" ? cells : contours)(tools.boxOf(map));
          // Someone may have moved it meanwhile, or left.
          if (turn === last) show();
        } catch (error) {
          if (turn === last) setNote(messageOf(error));
        }
      };
      redraw.current = () => void draw();
      mark.current = () =>
        map.setFilter("zones-marked", ["in", ["get", "number"], ["literal", now.current.marked]]);
      mark.current();
      void draw();
      map.on("moveend", redraw.current);
      return () => {
        last = -1;
        redraw.current = () => {};
        mark.current = () => {};
        leave?.();
      };
    },
    [file, kind, together],
  );
  return (
    <div className="stack tight">
      <WorldMap label={label} box={box} onReady={ready} />
      <p className="muted" aria-live="polite">
        {note}
      </p>
    </div>
  );
}
