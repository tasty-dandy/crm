import { type ReactNode, useCallback, useEffect, useMemo, useState } from "react";
import { request } from "../api/client.ts";
import type { Site } from "../api/types/Site.ts";
import { LoadFailure } from "../ui/controls.tsx";
import { Entrance } from "./Entrance.tsx";
import { CurrentPlace, placeOf } from "./site.ts";
import { t } from "../i18n/index.ts";

/** Learns at which address the page is before showing anything. */
export function WithSite({ children }: { children: ReactNode }) {
  const [site, setSite] = useState<Site | null>(null);
  const [error, setError] = useState<unknown>(null);
  const load = useCallback(() => {
    request<Site>("GET", "/auth/site").then(
      (found) => {
        setSite(found);
        setError(null);
      },
      (reason: unknown) => setError(reason),
    );
  }, []);
  useEffect(load, [load]);
  const place = useMemo(
    () =>
      site && {
        ...placeOf(site, window.location),
        update: (change: Partial<Site>) => setSite({ ...site, ...change }),
      },
    [site],
  );
  if (place) return <CurrentPlace value={place}>{children}</CurrentPlace>;
  if (!error) return null;
  return (
    <Entrance title="CRM" intro={t.core.tagline}>
      <LoadFailure error={error} retry={load} />
    </Entrance>
  );
}
