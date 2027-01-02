import type { ZoneProgress } from "../../api/types/ZoneProgress.ts";
import { t } from "../../i18n/index.ts";
import { number } from "../../i18n/words.ts";
import type { Box } from "../../map/places.ts";
import { type Together, ZoneMap } from "./ZoneMap.tsx";

/** What the file draws, and the cells that it becomes: both show the same place. */
export function TwoMaps({
  file,
  box,
  version,
  together,
  marked,
}: {
  file: string;
  box: Box;
  version: string;
  together: Together;
  marked?: number[];
}) {
  const texts = t.territories.zones;
  return (
    <section className="card stack">
      <div className="zone-maps">
        {(["contours", "cells"] as const).map((kind) => (
          <div key={kind} className="stack tight">
            <h2>{texts.maps[kind]}</h2>
            <ZoneMap
              kind={kind}
              file={file}
              version={version}
              box={box}
              label={texts.maps[kind]}
              together={together}
              {...(marked && { marked })}
            />
          </div>
        ))}
      </div>
      <p className="muted">{texts.centreRule}</p>
    </section>
  );
}

export function Progress({ progress: { done, total } }: { progress: ZoneProgress }) {
  const texts = t.territories.zones;
  return (
    <div className="banner info">
      <progress max={total} value={done} aria-label={texts.underway} />
      <span>{texts.computing(number(done), number(total))}</span>
    </div>
  );
}
