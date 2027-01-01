/** What a rule of the company refuses, and how to go on all the same for who can. */
import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { ApiError } from "../api/error.ts";
import type { RefusedBy } from "../api/types/RefusedBy.ts";
import { t } from "../i18n/index.ts";
import { named } from "../i18n/names.ts";
import { Button, Dialog, Labeled } from "./controls.tsx";

interface Rules {
  action: string;
  rules: RefusedBy[];
}

/** The rules that refused it, if it is what the error tells. */
export function refusedBy(error: unknown): Rules | null {
  const reason = error instanceof ApiError ? error.reason : null;
  return reason?.reason === "refused_by_rules" ? reason : null;
}

const keys = new WeakMap<object, number>();
let last = 0;
/** One for each error. */
export function keyOf(error: unknown): number {
  const known = keys.get(error as object);
  if (known !== undefined) return known;
  last += 1;
  keys.set(error as object, last);
  return last;
}

export function Refused({ error, action, rules }: Rules & { error: ApiError }) {
  const [asking, setAsking] = useState(false);
  const stale = useStale(asking);
  const { insist } = error;
  return (
    <div role="alert" className="banner warm">
      <div className="stack tight">
        {rules.map((rule) => (
          <p key={rule.key}>
            {rule.broken ? t.refusals.broken(named(rule.labels)) : named(rule.message)}
          </p>
        ))}
      </div>
      {insist && !stale && (
        <Button onClick={() => setAsking(true)}>{t.refusals.override}</Button>
      )}
      {asking &&
        insist &&
        // Not inside the form that was refused.
        createPortal(
          <Insisting
            action={action}
            rules={rules}
            onConfirm={insist}
            onClose={() => setAsking(false)}
          />,
          document.body,
        )}
    </div>
  );
}

/**
 * What was refused is what was sent. Once something else is typed, it has to be sent first: the
 * rules may not refuse it any more, and nothing that was typed since would be kept.
 */
function useStale(asking: boolean) {
  const [stale, setStale] = useState(false);
  const paused = useRef(asking);
  useEffect(() => {
    paused.current = asking;
  });
  useEffect(() => {
    const change = () => {
      if (!paused.current) setStale(true);
    };
    document.addEventListener("input", change, true);
    return () => document.removeEventListener("input", change, true);
  }, []);
  return stale;
}

function Insisting({
  action,
  rules,
  onConfirm,
  onClose,
}: Rules & { onConfirm: (why: string) => void; onClose: () => void }) {
  const [why, setWhy] = useState("");
  const [missing, setMissing] = useState(false);
  const texts = t.refusals.anyway[action as keyof typeof t.refusals.anyway] ?? t.refusals.anyway.other;
  return (
    <Dialog title={t.refusals.question(texts)} onClose={onClose}>
      <p className="muted">{t.refusals.rules(rules.map(({ labels }) => named(labels)))}</p>
      <Labeled label={t.refusals.why} help={t.refusals.whyHelp} error={missing ? t.reasons.required : null}>
        {(attributes) => (
          <textarea
            {...attributes}
            rows={3}
            required
            value={why}
            onChange={({ target }) => {
              setWhy(target.value);
              setMissing(false);
            }}
          />
        )}
      </Labeled>
      <p className="muted">{t.refusals.once}</p>
      <div className="row">
        <Button
          primary
          writes
          onClick={() => {
            setMissing(why.trim() === "");
            if (why.trim() !== "") onConfirm(why.trim());
          }}
        >
          {texts}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}
