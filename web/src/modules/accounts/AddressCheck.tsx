/** What the service of the addresses finds while someone types one, and when they ask for it. */
import { useEffect, useState } from "react";
import type { FillProposal } from "../../api/types/FillProposal.ts";
import type { FillView } from "../../api/types/FillView.ts";
import { ApiError } from "../../api/error.ts";
import { t } from "../../i18n/index.ts";
import { messageOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import { Button } from "../../ui/controls.tsx";
import { useSettled } from "../../ui/useSettled.ts";
import { useFills, useFound } from "../services/queries.ts";
import { isUnsure, knows, sameAs, searched, type Written } from "./checking.ts";
import { ADDRESSES } from "./kind.ts";

/** Below, a site would find anything. */
const LEAST = 3;

/** The service that checks the addresses, unless the company uses none. */
export const useAddressService = (): FillView | undefined =>
  useFills().data?.find(({ target }) => target === ADDRESSES);

/**
 * `suggestions` goes below the street, `result` after the town.
 *
 * `verified`: it is as the service found it. `pressed`: whether someone asked for it before the
 * form opened. `onTake`: what someone chose, or what says just what they typed.
 */
export function useAddressCheck({
  written,
  country,
  verified,
  pressed: first,
  onTake,
}: {
  written: Written;
  country: string;
  verified: boolean;
  pressed: boolean;
  onTake: (found: FillProposal) => void;
}) {
  const service = useAddressService();
  const text = searched(written);
  const settled = useSettled(text);
  const [typing, setTyping] = useState(false);
  /** The text that someone asked to check. */
  const [pressed, setPressed] = useState<string | null>(first ? text : null);
  const known = knows(service, country);
  const isPressed = pressed === text;
  const asks = known && !verified && text.length >= LEAST && (typing || isPressed);
  const found = useFound(ADDRESSES, asks && (isPressed || settled === text) ? text : null);
  const waiting = asks && ((!isPressed && settled !== text) || found.isFetching);
  const results = asks && !waiting && !found.error ? found.data : undefined;
  const same = isPressed && results ? sameAs(written, results) : undefined;
  useEffect(() => {
    if (same) onTake(same);
    // Once for each answer.
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [same]);
  const texts = t.accounts.checking;
  const take = (one: FillProposal) => {
    setTyping(false);
    setPressed(null);
    onTake(one);
  };
  return {
    /** Someone changes what is looked for. */
    typed: () => setTyping(true),
    suggestions: service && results && results.length > 0 && !same && (
      <div className="found">
        <ul aria-label={t.services.proposals}>
          {results.map((one, index) => (
            // They never move: another search has others.
            // oxlint-disable-next-line react/no-array-index-key
            <li key={index}>
              <button type="button" onClick={() => take(one)}>
                <Result one={one} />
              </button>
            </li>
          ))}
        </ul>
        <small>{texts.source(named(service.labels))}</small>
      </div>
    ),
    result: known && (
      <>
        <output>{told()}</output>
        {!verified && text && (
          <div>
            <Button
              busy={isPressed && waiting}
              onClick={() => {
                // Once more, if the site did not answer.
                if (isPressed && found.error) void found.refetch();
                setPressed(text);
              }}
            >
              {texts.check}
            </Button>
          </div>
        )}
      </>
    ),
  };

  function told() {
    if (verified) return <span className="banner good">{texts.verified}</span>;
    if (!asks) return null;
    if (waiting) return <span className="muted">{t.services.searching}</span>;
    if (found.error) {
      // Why is told to whoever sets the service.
      const { error } = found;
      const often = error instanceof ApiError && error.reason?.reason === "service_too_many_calls";
      return (
        <span className="error">
          {often ? messageOf(error) : t.services.silent} {texts.saveAnyway}
        </span>
      );
    }
    // Someone who is still typing knows that it is not all there.
    const isWhole = isPressed || (written.line1.trim() !== "" && written.city.trim() !== "");
    if (!results || same || !isWhole) return null;
    if (results.length === 0) return <span className="banner warm">{texts.unknown}</span>;
    return (
      <span className="banner warm">{results.every(isUnsure) ? texts.noNumber : texts.choose}</span>
    );
  }
}

function Result({ one }: { one: FillProposal }) {
  const { line1, postal_code, city } = one.fields as Partial<Written>;
  if (!line1) return <>{one.title}</>;
  return (
    <>
      <strong>{line1}</strong>
      <span className="muted">
        {[postal_code, city].filter(Boolean).join(" ")}
        {isUnsure(one) && ` · ${t.accounts.checking.numberUnknown}`}
      </span>
    </>
  );
}
