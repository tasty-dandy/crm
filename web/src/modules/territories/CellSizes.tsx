import { useQuery, useQueryClient } from "@tanstack/react-query";
import type { GeoJSONSource, Map as MapLibre } from "maplibre-gl";
import { useCallback, useEffect, useRef, useState } from "react";
import type { TerritoryGrid } from "../../api/types/TerritoryGrid.ts";
import type { TerritoryLevels } from "../../api/types/TerritoryLevels.ts";
import { useAction } from "../../api/useAction.ts";
import { useCountryName } from "../../core/countries.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { problemOf, textOf } from "../../i18n/messages.ts";
import { number } from "../../i18n/words.ts";
import { openedOn } from "../../map/places.ts";
import { type Tools, WorldMap } from "../../map/WorldMap.tsx";
import { Button, ErrorNote, LoadFailure, Loading, SaveButton, Select } from "../../ui/controls.tsx";
import { equal } from "../../ui/typing.ts";
import "./territories.css";

const PATH = "/territories/grid";

/** The largest and the smallest cells that the company works with, and what they look like. */
export function CellSizes({ onChanged }: { onChanged: (changed: boolean) => void }) {
  const { tenant, api } = useTenant();
  const found = useQuery({
    queryKey: [tenant.id, "territories", "grid"],
    queryFn: () => api<TerritoryGrid>("GET", PATH),
    // Until all the addresses have their new cell.
    refetchInterval: ({ state }) => (state.data?.computing ? 2000 : false),
    refetchOnMount: "always",
  });
  return (
    <section className="card stack cell-sizes" aria-labelledby="cell-sizes">
      <h2 id="cell-sizes">{t.territories.sizes.title}</h2>
      <p className="muted">{t.territories.sizes.help}</p>
      {found.data ? (
        <Sizes grid={found.data} onChanged={onChanged} />
      ) : found.error ? (
        <LoadFailure error={found.error} retry={() => void found.refetch()} />
      ) : (
        <Loading />
      )}
    </section>
  );
}

function Sizes({ grid, onChanged }: { grid: TerritoryGrid; onChanged: (changed: boolean) => void }) {
  const { tenant, perform } = useTenant();
  const queryClient = useQueryClient();
  const countryOf = useCountryName();
  const [typed, setTyped] = useState<TerritoryLevels | null>(null);
  const now = typed ?? grid.chosen;
  const changed = !equal(now, grid.chosen);
  useEffect(() => onChanged(changed), [changed, onChanged]);
  const save = useAction({
    mutationFn: (body: TerritoryLevels) => perform<TerritoryGrid>(grid.save, "PUT", PATH, body),
    onSuccess: (kept) => queryClient.setQueryData([tenant.id, "territories", "grid"], kept),
  });
  const locked = grid.save.off !== null;
  const texts = t.territories.sizes;
  const reversed = now.largest > now.smallest;
  const options = grid.levels.map(({ level }) => ({
    value: String(level),
    label: texts.levelOf(String(level)),
  }));
  const change = (one: Partial<TerritoryLevels>) => {
    save.reset();
    setTyped({ ...now, ...one });
  };
  const problem = problemOf(save.error, "smallest");
  return (
    <div className="cell-sizes-parts">
      <form
        className="stack"
        aria-labelledby="cell-sizes"
        onSubmit={(event) => {
          event.preventDefault();
          if (changed && !reversed && !locked && !save.isPending) save.mutate(now);
        }}
      >
        <div className="cell-sizes-choice">
          <Select
            label={texts.largest}
            value={String(now.largest)}
            disabled={locked}
            options={options}
            onChange={(level) => change({ largest: Number(level) })}
          />
          <Select
            label={texts.smallest}
            value={String(now.smallest)}
            disabled={locked}
            options={options}
            error={reversed ? textOf({ reason: "levels_reversed" }) : problem}
            onChange={(level) => change({ smallest: Number(level) })}
          />
        </div>
        <div className="inner-table">
          <table aria-labelledby="cell-sizes">
            <thead>
              <tr>
                <th scope="col">{texts.level}</th>
                <th scope="col">{texts.area}</th>
                <th scope="col">{texts.landmark}</th>
              </tr>
            </thead>
            <tbody>
              {grid.levels.map(({ level, area }) => (
                <tr
                  key={level}
                  className={level >= now.largest && level <= now.smallest ? "in-use" : undefined}
                >
                  <td>{level}</td>
                  <td>{number(area < 1 ? Math.round(area * 10) / 10 : Math.round(area))} km²</td>
                  <td>{texts.landmarks[level]}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        {grid.computing && (
          <output className="banner info">
            {texts.computing(number(grid.computing.done), number(grid.computing.total))}
          </output>
        )}
        {!problem && <ErrorNote error={save.error} />}
        <div className="row">
          <SaveButton changed={changed} busy={save.isPending} locked={locked} idle={reversed} />
          <Button idle={!changed} onClick={() => change(grid.chosen)}>
            {t.common.cancel}
          </Button>
        </div>
      </form>
      <Preview
        key={tenant.country}
        levels={reversed ? { largest: now.largest, smallest: now.largest } : now}
        country={tenant.country}
        title={texts.country(countryOf(tenant.country))}
      />
    </div>
  );
}

/** More than that in sight says nothing any more. */
const MOST = 1500;

function Preview({
  levels,
  country,
  title,
}: {
  levels: TerritoryLevels;
  country: string;
  title: string;
}) {
  const [shown, setShown] = useState<{ level: number; inside: number } | null>(null);
  const [box] = useState(() => openedOn(country));
  const wanted = useRef(levels);
  const redraw = useRef(() => {});
  useEffect(() => {
    wanted.current = levels;
    redraw.current();
  }, [levels]);
  const ready = useCallback(
    (map: MapLibre, tools: Tools) => {
      const empty = { type: "FeatureCollection" as const, features: [] };
      map.addSource("cells", { type: "geojson", data: empty });
      map.addLayer(
        {
          id: "cells",
          type: "fill",
          source: "cells",
          paint: {
            "fill-color": ["case", ["get", "one"], "#e08a00", "#2350c9"],
            "fill-opacity": ["case", ["get", "one"], 0.85, 0.16],
          },
        },
        tools.UNDER,
      );
      map.addLayer(
        {
          id: "cells-border",
          type: "line",
          source: "cells",
          paint: { "line-color": "#2350c9", "line-width": 1, "line-opacity": 0.55 },
        },
        tools.UNDER,
      );
      map.addLayer(
        {
          id: "country",
          type: "line",
          source: "world",
          "source-layer": "countries",
          filter: ["==", ["get", "iso"], country],
          paint: { "line-color": "#16358a", "line-width": 1.6 },
        },
        tools.UNDER,
      );
      const draw = () => {
        const { largest, smallest } = wanted.current;
        const seen = tools.boxOf(map);
        const level = tools.levelWithin(seen, { largest, smallest }, MOST);
        const cells = level === null ? null : tools.cellsWithin(seen, level, MOST);
        const source = map.getSource<GeoJSONSource>("cells");
        if (!cells || level === null) {
          source?.setData(empty);
          setShown(null);
          return;
        }
        const middle = map.getCenter().wrap();
        const one = tools.cellAt(middle.lat, middle.lng, level, smallest);
        const all = cells.includes(one) ? cells : [...cells, one];
        source?.setData(
          tools.drawn(all, smallest, tools.finerFor(all.length), (cell) => ({ one: cell === one })),
        );
        setShown({ level, inside: tools.countInside(one, smallest) });
      };
      redraw.current = draw;
      draw();
      map.on("moveend", draw);
      return () => {
        redraw.current = () => {};
      };
    },
    [country],
  );
  const texts = t.territories.sizes;
  return (
    <div className="stack tight">
      <h3>{title}</h3>
      <WorldMap label={title} box={box} onReady={ready} />
      <p className="muted" aria-live="polite">
        {!shown
          ? texts.zoom
          : shown.inside === 1
            ? texts.alone(String(shown.level))
            : texts.shown(String(shown.level), number(shown.inside), String(levels.smallest))}
      </p>
    </div>
  );
}
