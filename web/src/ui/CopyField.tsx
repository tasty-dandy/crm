import { useRef, useState } from "react";
import { t } from "../i18n/index.ts";
import { Button, Labeled } from "./controls.tsx";

/** A value to take elsewhere. */
export function CopyField({ label, value }: { label: string; value: string }) {
  const input = useRef<HTMLInputElement>(null);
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
            <input {...attributes} ref={input} readOnly value={value} />
            <Button onClick={() => void copy()}>{t.providers.copy}</Button>
          </span>
        )}
      </Labeled>
      <output className="muted">{copied && t.providers.copied}</output>
    </div>
  );
}
