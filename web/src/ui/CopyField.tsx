import { useRef, useState } from "react";
import { t } from "../i18n/index.ts";
import { Button, Labeled } from "./controls.tsx";

/** A value to take elsewhere. `rows`: how many of its lines are seen, when it has several. */
export function CopyField({ label, value, rows }: { label: string; value: string; rows?: number }) {
  const input = useRef<HTMLInputElement & HTMLTextAreaElement>(null);
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(value);
      setCopied(true);
    } catch {
      // Not allowed by the browser: ready to be copied by hand.
      input.current?.select();
    }
  };
  return (
    <div className="stack tight">
      <Labeled label={label}>
        {(attributes) => (
          <span className="reach-row">
            {rows ? (
              <textarea {...attributes} ref={input} readOnly rows={rows} value={value} spellCheck={false} />
            ) : (
              <input {...attributes} ref={input} readOnly value={value} />
            )}
            <Button onClick={() => void copy()}>{t.providers.copy}</Button>
          </span>
        )}
      </Labeled>
      <output className="muted">{copied && t.providers.copied}</output>
    </div>
  );
}
