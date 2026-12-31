import { type ReactNode, useEffect, useState, useSyncExternalStore } from "react";
import type { Culture } from "../api/types/Culture.ts";
import { ApiError } from "../api/error.ts";
import * as i18n from "../i18n/index.ts";
import { LoadFailure } from "../ui/controls.tsx";
import { showIn } from "./culture.ts";

const current = () => `${i18n.culture} ${i18n.reference}`;

/**
 * Shows its content once its texts are there. Only one at a time: texts, dates
 * and numbers are in the same language everywhere on the page.
 */
export function WithCulture({
  culture,
  reference = culture,
  children,
}: {
  culture: Culture;
  /** Of the tenant, when there is one. */
  reference?: Culture;
  children: ReactNode;
}) {
  const ready = useSyncExternalStore(i18n.subscribe, current) === `${culture} ${reference}`;
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    if (!ready) showIn(culture, reference).catch(() => setFailed(true));
  }, [ready, culture, reference]);
  if (ready) return children;
  if (!failed) return null;
  // A new version may have replaced the files of this one.
  return (
    <LoadFailure error={new ApiError(0, "unreachable")} retry={() => window.location.reload()} />
  );
}
