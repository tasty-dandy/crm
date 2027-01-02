import { type ReactNode, useRef, useState } from "react";
import { t } from "../../i18n/index.ts";
import { Button } from "../../ui/controls.tsx";

/** As the server: what is heavier is not even sent. */
const MEGABYTES = 50;

interface Props {
  children: ReactNode;
  onPick: (file: File) => void;
  /** With the reason. */
  onRefused: (why: string) => void;
  busy?: boolean;
  /** Why not now. */
  off?: string | null;
  primary?: boolean;
  label?: string;
}

const taker = ({ onPick, onRefused }: Pick<Props, "onPick" | "onRefused">) => (file: File) => {
  if (file.size > MEGABYTES * 1024 * 1024) {
    return onRefused(t.reasons.file_too_big({ megabytes: MEGABYTES }));
  }
  onPick(file);
};

/** Takes a spreadsheet of this computer. */
export function FilePicker({ children, busy = false, off, primary, label, ...taken }: Props) {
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
        accept=".xlsx,.csv"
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

/** The same, where a file can be dropped too. */
export function FileDrop({ busy, name, ...taken }: Omit<Props, "children"> & { name?: string }) {
  const [over, setOver] = useState(false);
  const take = taker(taken);
  return (
    <div
      className={`import-drop ${over ? "over" : ""}`}
      onDragOver={(event) => {
        event.preventDefault();
        setOver(true);
      }}
      onDragLeave={() => setOver(false)}
      onDrop={(event) => {
        event.preventDefault();
        setOver(false);
        const file = event.dataTransfer.files[0];
        if (file && !busy) take(file);
      }}
    >
      {name ? <strong>{name}</strong> : <span>{t.imports.drop}</span>}
      <FilePicker {...taken} {...(busy !== undefined && { busy })}>
        {busy ? t.imports.reading : name ? t.imports.otherFile : t.imports.choose}
      </FilePicker>
      <small className="muted">{t.imports.limits}</small>
    </div>
  );
}
