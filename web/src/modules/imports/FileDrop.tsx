import { useState } from "react";
import { t } from "../../i18n/index.ts";
import { type FileProps, FilePicker, taker } from "../../ui/FilePicker.tsx";

/** The same, where a file can be dropped too. */
export function FileDrop({ busy, name, ...taken }: Omit<FileProps, "children"> & { name?: string }) {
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
