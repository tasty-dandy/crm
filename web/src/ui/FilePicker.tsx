import { type ReactNode, useRef } from "react";
import { t } from "../i18n/index.ts";
import { Button } from "./controls.tsx";

/** As the server: what is heavier is not even sent. */
const MEGABYTES = 50;

export interface FileProps {
  children: ReactNode;
  onPick: (file: File) => void;
  /** With the reason. */
  onRefused: (why: string) => void;
  busy?: boolean;
  /** Why not now. */
  off?: string | null;
  primary?: boolean;
  label?: string;
  /** Other files than spreadsheets, with their own limit. */
  accept?: string;
  megabytes?: number;
}

export const taker = ({ onPick, onRefused, megabytes = MEGABYTES }: Pick<FileProps, "onPick" | "onRefused" | "megabytes">) => (file: File) => {
  if (file.size > megabytes * 1024 * 1024) {
    return onRefused(t.reasons.file_too_big({ megabytes }));
  }
  onPick(file);
};

/** Takes a spreadsheet of this computer, unless `accept` says otherwise. */
export function FilePicker({ children, busy = false, off, primary, label, accept = ".xlsx,.csv", ...taken }: FileProps) {
  const input = useRef<HTMLInputElement>(null);
  const take = taker(taken);
  return (
    <>
      <Button
        writes
        busy={busy}
        idle={Boolean(off)}
        title={off ?? undefined}
        aria-label={label}
        {...(primary && { primary })}
        onClick={() => input.current?.click()}
      >
        {children}
      </Button>
      <input
        ref={input}
        type="file"
        hidden
        accept={accept}
        aria-label={label ?? t.imports.file}
        onChange={({ target }) => {
          const file = target.files?.[0];
          if (file) take(file);
          // The same one again, once it is corrected.
          target.value = "";
        }}
      />
    </>
  );
}
