/** The name of something new in another language, proposed from the one that is typed. */
import { useEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import type { Language } from "../../../api/types/Language.ts";
import type { NameToTranslate } from "../../../api/types/NameToTranslate.ts";
import type { ProposedName } from "../../../api/types/ProposedName.ts";
import { useTenant } from "../../../core/tenant.ts";
import { canPropose } from "./naming.ts";

/** After the last key: a name is not sent letter by letter. */
const PAUSE = 600;

interface Names {
  from: Language;
  to: Language;
  /** The one that is typed. */
  name: string;
  /** What is there in the other language. */
  other: string;
}

/**
 * Tells `onPropose` what to put in the other language. Nothing is told when it cannot be
 * translated: it is then typed by hand. Returns whether the one there was proposed.
 */
export function useProposedName(
  { from, to, name, other }: Names,
  enabled: boolean,
  onPropose: (name: string) => void,
): boolean {
  const { api, can } = useTenant();
  const [proposed, setProposed] = useState<string | null>(null);
  const asks = enabled && from !== to && can("schemas.write");
  const typed = name.trim();
  // What is there when the answer comes, which may not be what was there when it was asked.
  const now = useRef({ api, typed, other, proposed, onPropose, asks });
  useEffect(() => {
    now.current = { api, typed, other, proposed, onPropose, asks };
  });
  /** What the other name is about already. */
  const done = useRef(other.trim() ? typed : "");
  useEffect(() => {
    if (!asks || typed === "" || typed === done.current) return;
    if (!canPropose(now.current.other, now.current.proposed)) return;
    let gone = false;
    const timer = setTimeout(async () => {
      const body: NameToTranslate = { name: typed, from, to };
      const found = await now.current.api<ProposedName>("POST", "/schemas/translation", body).then(
        (answer) => answer.name,
        () => null,
      );
      const { other, proposed, onPropose, asks } = now.current;
      if (gone || !found || !asks || !canPropose(other, proposed)) return;
      done.current = typed;
      // At once: the next answer is then written on what this one changed.
      flushSync(() => {
        setProposed(found);
        onPropose(found);
      });
    }, PAUSE);
    return () => {
      gone = true;
      clearTimeout(timer);
    };
  }, [asks, typed, from, to]);
  return proposed !== null && other === proposed;
}
