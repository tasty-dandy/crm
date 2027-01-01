/** The name in English of something new, proposed from the one that is typed. */
import { useEffect, useRef, useState } from "react";
import type { Language } from "../../../api/types/Language.ts";
import type { NameToTranslate } from "../../../api/types/NameToTranslate.ts";
import type { ProposedName } from "../../../api/types/ProposedName.ts";
import { useTenant } from "../../../core/tenant.ts";
import { canPropose } from "./naming.ts";

/** After the last key: a name is not sent letter by letter. */
const PAUSE = 600;

interface Names {
  language: Language;
  /** In this language. */
  name: string;
  english: string;
}

/**
 * Tells `onPropose` what to put in the name in English. Nothing is told when it cannot be
 * translated: it is then typed by hand. Returns whether the one there was proposed.
 */
export function useEnglishName(
  { language, name, english }: Names,
  enabled: boolean,
  onPropose: (english: string) => void,
): boolean {
  const { api, can } = useTenant();
  const [proposed, setProposed] = useState<string | null>(null);
  const asks = enabled && language !== "en" && can("schemas.write");
  const typed = name.trim();
  // What is there when the answer comes, which may not be what was there when it was asked.
  const now = useRef({ api, typed, english, proposed, onPropose, asks });
  useEffect(() => {
    now.current = { api, typed, english, proposed, onPropose, asks };
  });
  /** What the name in English is about already. */
  const done = useRef(english.trim() ? typed : "");
  useEffect(() => {
    if (!asks || typed === "" || typed === done.current) return;
    if (!canPropose(now.current.english, now.current.proposed)) return;
    let gone = false;
    const timer = setTimeout(async () => {
      const body: NameToTranslate = { name: typed, language };
      const found = await now.current.api<ProposedName>("POST", "/schemas/english", body).then(
        (answer) => answer.name,
        () => null,
      );
      const { english, proposed, onPropose, asks } = now.current;
      if (gone || !found || !asks || !canPropose(english, proposed)) return;
      done.current = typed;
      setProposed(found);
      onPropose(found);
    }, PAUSE);
    return () => {
      gone = true;
      clearTimeout(timer);
    };
  }, [asks, typed, language]);
  return proposed !== null && english === proposed;
}
