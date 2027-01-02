/**
 * The map itself, loaded only by the pages that have one. Everything comes from the CRM: the
 * base map is a single file (`world.pmtiles`, made by `web/map/build.sh`), read by parts. The
 * page may not call any other site.
 */
import {
  addProtocol,
  AttributionControl,
  Map as MapLibre,
  NavigationControl,
  setWorkerUrl,
  type StyleSpecification,
} from "maplibre-gl";
import workerUrl from "maplibre-gl/dist/maplibre-gl-worker.mjs?worker&url";
import "maplibre-gl/dist/maplibre-gl.css";
import { Protocol } from "pmtiles";
import type { Box } from "./places.ts";
import world from "./world.pmtiles?url";

setWorkerUrl(workerUrl);
addProtocol("pmtiles", new Protocol().tile);

/** What a module draws goes under the names of the towns. */
export const UNDER = "places";

const style = (): StyleSpecification => ({
  version: 8,
  sources: {
    world: {
      type: "vector",
      url: `pmtiles://${new URL(world, window.location.href).href}`,
      attribution: "Natural Earth, GeoNames (CC BY 4.0)",
    },
  },
  layers: [
    { id: "sea", type: "background", paint: { "background-color": "#dbe7f6" } },
    {
      id: "land",
      type: "fill",
      source: "world",
      "source-layer": "countries",
      paint: { "fill-color": "#fbfbf8" },
    },
    {
      id: "urban",
      type: "fill",
      source: "world",
      "source-layer": "urban",
      paint: { "fill-color": "#e9e5dd" },
    },
    {
      id: "lakes",
      type: "fill",
      source: "world",
      "source-layer": "lakes",
      paint: { "fill-color": "#dbe7f6" },
    },
    {
      id: "rivers",
      type: "line",
      source: "world",
      "source-layer": "rivers",
      paint: { "line-color": "#b5cdea", "line-width": ["interpolate", ["linear"], ["zoom"], 4, 0.5, 10, 2] },
    },
    {
      id: "roads",
      type: "line",
      source: "world",
      "source-layer": "roads",
      paint: { "line-color": "#d8cfc0", "line-width": ["interpolate", ["linear"], ["zoom"], 5, 0.5, 11, 3] },
    },
    {
      id: "regions",
      type: "line",
      source: "world",
      "source-layer": "regions",
      paint: { "line-color": "#c3c9d6", "line-width": 0.8, "line-dasharray": [3, 2] },
    },
    {
      id: "borders",
      type: "line",
      source: "world",
      "source-layer": "borders",
      paint: { "line-color": "#7f89a3", "line-width": 1.2 },
    },
    {
      id: UNDER,
      type: "symbol",
      source: "world",
      "source-layer": "places",
      layout: {
        "text-field": ["get", "name"],
        // Without any address for the letters, the map takes those of the computer.
        "text-font": ["Inter Variable"],
        "text-size": ["interpolate", ["linear"], ["get", "rank"], 30, 11, 65, 15],
        "symbol-sort-key": ["-", 0, ["get", "rank"]],
        "text-padding": 6,
      },
      paint: { "text-color": "#151b2e", "text-halo-color": "#ffffff", "text-halo-width": 1.4 },
    },
  ],
});

export interface MapTexts {
  /** Of the map, for screen readers. */
  label: string;
  zoomIn: string;
  zoomOut: string;
  attribution: string;
}

export function createMap(container: HTMLElement, box: Box, texts: MapTexts): MapLibre {
  const map = new MapLibre({
    container,
    style: style(),
    bounds: box,
    fitBoundsOptions: { padding: 16 },
    maxZoom: 16,
    attributionControl: false,
    // Flat, and the north above: cells are compared with each other.
    pitchWithRotate: false,
    dragRotate: false,
    touchPitch: false,
    locale: {
      "Map.Title": texts.label,
      "NavigationControl.ZoomIn": texts.zoomIn,
      "NavigationControl.ZoomOut": texts.zoomOut,
      "AttributionControl.ToggleAttribution": texts.attribution,
    },
  });
  map.touchZoomRotate.disableRotation();
  map.keyboard.disableRotation();
  map.addControl(new NavigationControl({ showCompass: false }), "top-right");
  map.addControl(new AttributionControl({ compact: false }), "bottom-right");
  return map;
}

/** What is in sight. */
export function boxOf(map: MapLibre): Box {
  const bounds = map.getBounds();
  return [
    bounds.getWest(),
    Math.max(-85, bounds.getSouth()),
    bounds.getEast(),
    Math.min(85, bounds.getNorth()),
  ];
}
