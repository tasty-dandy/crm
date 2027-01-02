import type { GeoJSONSource, Map as MapLibre } from "maplibre-gl";
import { useCallback, useEffect, useId, useRef, useState } from "react";
import { t } from "../../i18n/index.ts";
import { textOf } from "../../i18n/messages.ts";
import { type Box, degrees, openedOn, rounded } from "../../map/places.ts";
import { WorldMap } from "../../map/WorldMap.tsx";
import { Button, TextInput } from "../../ui/controls.tsx";

/** As it is typed. */
export interface Typed {
  latitude: string;
  longitude: string;
}

const MOST = { latitude: 90, longitude: 180 };

/** What was typed, once it can be sent: `undefined` while it is no place. */
export function placeOf({ latitude, longitude }: Typed) {
  const [north, east] = [degrees(latitude, MOST.latitude), degrees(longitude, MOST.longitude)];
  if (north === undefined || east === undefined || (north === null) !== (east === null)) return undefined;
  return { latitude: north, longitude: east };
}

/** Around a place, close enough to see a town. */
const around = (latitude: number, longitude: number): Box => [
  longitude - 0.15,
  Math.max(-85, latitude - 0.1),
  longitude + 0.15,
  Math.min(85, latitude + 0.1),
];

/**
 * Where an address is: typed, or clicked on a map. `outdated`: the address was written otherwise
 * since. `onConfirm`: someone says that it is right all the same.
 */
export function PositionInput({
  typed,
  country,
  outdated,
  checked,
  problems,
  onChange,
  onConfirm,
}: {
  typed: Typed;
  /** Where the map opens. */
  country: string;
  outdated: boolean;
  /** Someone tried to save: what is missing is told. */
  checked: boolean;
  problems: Partial<Record<keyof Typed, string>>;
  onChange: (typed: Typed) => void;
  onConfirm?: () => void;
}) {
  const [open, setOpen] = useState(false);
  const title = useId();
  const texts = t.territories.position;
  const problemOf = (key: keyof Typed) => {
    const value = degrees(typed[key], MOST[key]);
    if (value === undefined) return textOf({ reason: "out_of_range", min: -MOST[key], max: MOST[key] });
    const other = typed[key === "latitude" ? "longitude" : "latitude"];
    if (checked && value === null && other.trim()) return textOf({ reason: "required" });
    return problems[key];
  };
  const input = (key: keyof Typed, label: string) => (
    <TextInput
      label={label}
      optional
      inputMode="decimal"
      autoComplete="off"
      value={typed[key]}
      onChange={(value) => onChange({ ...typed, [key]: value })}
      error={problemOf(key)}
    />
  );
  return (
    <section className="stack tight position" aria-labelledby={title}>
      <h3 id={title}>{texts.title}</h3>
      {outdated && (
        <div className="banner warm">
          <span>{onConfirm ? texts.outdated : texts.willBeOutdated}</span>{" "}
          {onConfirm && <Button onClick={onConfirm}>{texts.confirm}</Button>}
        </div>
      )}
      <div className="position-typed">
        {input("latitude", texts.latitude)}
        {input("longitude", texts.longitude)}
      </div>
      <div className="row">
        <Button aria-expanded={open} onClick={() => setOpen(!open)}>
          {open ? texts.closeMap : texts.openMap}
        </Button>
        {(typed.latitude || typed.longitude) && (
          <Button onClick={() => onChange({ latitude: "", longitude: "" })}>{texts.remove}</Button>
        )}
      </div>
      {open && <PositionMap typed={typed} country={country} onChange={onChange} />}
    </section>
  );
}

const pointAt = (typed: Typed) => {
  const place = placeOf(typed);
  const found = place && place.latitude !== null && place.longitude !== null;
  return {
    type: "FeatureCollection" as const,
    features: found
      ? [
          {
            type: "Feature" as const,
            properties: {},
            geometry: { type: "Point" as const, coordinates: [place.longitude!, place.latitude!] },
          },
        ]
      : [],
  };
};

function PositionMap({
  typed,
  country,
  onChange,
}: {
  typed: Typed;
  country: string;
  onChange: (typed: Typed) => void;
}) {
  const [box] = useState(() => {
    const place = placeOf(typed);
    return place?.latitude != null && place.longitude !== null
      ? around(place.latitude, place.longitude)
      : openedOn(country);
  });
  const now = useRef({ typed, onChange });
  const redraw = useRef(() => {});
  useEffect(() => {
    now.current = { typed, onChange };
    redraw.current();
  }, [typed, onChange]);
  const ready = useCallback((map: MapLibre) => {
    map.addSource("position", { type: "geojson", data: pointAt(now.current.typed) });
    map.addLayer({
      id: "position",
      type: "circle",
      source: "position",
      paint: {
        "circle-radius": 8,
        "circle-color": "#c2185b",
        "circle-stroke-color": "#ffffff",
        "circle-stroke-width": 3,
      },
    });
    map.getCanvas().style.cursor = "crosshair";
    redraw.current = () => map.getSource<GeoJSONSource>("position")?.setData(pointAt(now.current.typed));
    map.on("click", ({ lngLat }) => {
      const { lat, lng } = lngLat.wrap();
      now.current.onChange({ latitude: String(rounded(lat)), longitude: String(rounded(lng)) });
    });
    return () => {
      redraw.current = () => {};
    };
  }, []);
  return (
    <>
      <p className="muted">{t.territories.position.click}</p>
      <WorldMap label={t.territories.position.map} box={box} onReady={ready} />
    </>
  );
}
