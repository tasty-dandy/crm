import { type ComponentProps, useRef } from "react";
import { t } from "../../i18n/index.ts";
import { Button } from "../../ui/controls.tsx";

interface Props {
  label: string;
  /** In bytes. */
  max: number;
  locked?: ComponentProps<typeof Button>["locked"];
  primary?: boolean;
  busy: boolean;
  onRead: (file: { name: string; text: string }) => void;
  /** With the reason. */
  onRefused: (why: string) => void;
}

/** Takes a contract among the files of this computer. */
export function ContractFile({ label, max, locked, primary, busy, onRead, onRefused }: Props) {
  const input = useRef<HTMLInputElement>(null);
  const take = async (file: File) => {
    // Not even sent: the server would not say more.
    if (file.size > max) return onRefused(t.reasons.contract_too_large({ max }));
    let text;
    try {
      text = new TextDecoder("utf-8", { fatal: true }).decode(await file.arrayBuffer());
    } catch {
      return onRefused(t.reasons.contract_unreadable({ line: null, column: null }));
    }
    onRead({ name: file.name, text });
  };
  return (
    <>
      <Button
        writes
        locked={locked}
        {...(primary && { primary })}
        busy={busy}
        onClick={() => input.current?.click()}
      >
        {label}
      </Button>
      <input
        ref={input}
        type="file"
        hidden
        accept=".json,.yaml,.yml"
        aria-label={label}
        onChange={({ target }) => {
          const file = target.files?.[0];
          if (file) void take(file);
          // The same one again, once it is corrected.
          target.value = "";
        }}
      />
    </>
  );
}
