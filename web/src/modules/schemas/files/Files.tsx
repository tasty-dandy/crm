/** The files of a record, as they are shown. */
import { useMutation } from "@tanstack/react-query";
import { type ReactNode, useState } from "react";
import type { Field } from "../../../api/types/Field.ts";
import type { JsonValue } from "../../../api/types/serde_json/JsonValue.ts";
import type { StoredFile } from "../../../api/types/StoredFile.ts";
import { t } from "../../../i18n/index.ts";
import { number } from "../../../i18n/words.ts";
import { Button, Dialog, ErrorNote, Loading } from "../../../ui/controls.tsx";
import type { ExtendedSchema } from "../schema.ts";
import { fileOf, fileText, type Values } from "../values.ts";
import { useDownload, useFileUrl } from "./content.ts";
import { badgeOf, detailOf, idsOf, isThere, opensHere } from "./files.ts";
import "./files.css";

type Known = StoredFile | null | undefined;

/** Small, or what kind of file it is without an image. */
export function Small({ file }: { file: Known }) {
  const shown = isThere(file) && file.small;
  const { url } = useFileUrl(file?.id ?? "", "small", shown);
  if (shown && url) return <img className="file-small" src={url} alt="" draggable={false} />;
  return (
    <span className="file-badge" aria-hidden="true">
      {isThere(file) ? badgeOf(file) : "–"}
    </span>
  );
}

/** A button that opens a file here, or that downloads it. */
export function Opens({ file, className, children }: { file: Known; className: string; children: ReactNode }) {
  const [open, setOpen] = useState(false);
  const download = useDownload();
  const saving = useMutation({ mutationFn: download });
  if (!isThere(file)) return <span className="muted">{children}</span>;
  const here = opensHere(file);
  const name = here ? t.schemas.files.open(file.name) : t.schemas.files.downloadThis(file.name);
  return (
    <>
      <button
        type="button"
        className={className}
        aria-label={name}
        title={file.name}
        aria-busy={saving.isPending || undefined}
        onClick={() => {
          if (here) setOpen(true);
          else if (!saving.isPending) saving.mutate(file);
        }}
      >
        {children}
      </button>
      {saving.error && <ErrorNote error={saving.error} />}
      {open && <Viewer file={file} onClose={() => setOpen(false)} />}
    </>
  );
}

function Viewer({ file, onClose }: { file: StoredFile; onClose: () => void }) {
  const { url, error } = useFileUrl(file.id, "content");
  const download = useDownload();
  const saving = useMutation({ mutationFn: download });
  return (
    <Dialog title={file.name} onClose={onClose}>
      <div className="file-viewer">
        {url ? (
          file.image ? (
            <img src={url} alt={file.name} />
          ) : (
            <iframe src={url} title={file.name} />
          )
        ) : error ? (
          <ErrorNote error={error} />
        ) : (
          <Loading />
        )}
      </div>
      <ErrorNote error={saving.error} />
      <div className="row">
        <Button busy={saving.isPending} onClick={() => saving.mutate(file)}>
          {t.schemas.files.download}
        </Button>
        <Button onClick={onClose}>{t.common.close}</Button>
      </div>
    </Dialog>
  );
}

interface Props {
  field: Field;
  value: JsonValue;
  schemas: ExtendedSchema[];
}

/** On the page of a record: images side by side, documents one under the other. */
export function FilesShown({ field, value, schemas }: Props) {
  const files = idsOf(value).map((id) => ({ id, file: fileOf(field, id, schemas) }));
  if (field.accepts === "images") {
    return (
      <ul className="file-tiles">
        {files.map(({ id, file }) => (
          <li key={id}>
            <Opens file={file} className="file-tile">
              {isThere(file) && file.small ? <Small file={file} /> : <span className="file-lost">{fileText(file)}</span>}
            </Opens>
          </li>
        ))}
      </ul>
    );
  }
  return (
    <ul className="file-lines">
      {files.map(({ id, file }) => (
        <li key={id}>
          <Small file={file} />
          <Opens file={file} className="link">
            {fileText(file)}
          </Opens>
          {isThere(file) && <span className="muted file-detail">{detailOf(file)}</span>}
        </li>
      ))}
    </ul>
  );
}

/** In the middle of a text: their names. */
export function FileNames({ field, value, schemas }: Props) {
  return idsOf(value).map((id, index) => {
    const file = fileOf(field, id, schemas);
    return (
      <span key={id}>
        {index > 0 && ", "}
        <Opens file={file} className="link">
          {fileText(file)}
        </Opens>
      </span>
    );
  });
}

/** In a list: the first image, or how many there are. */
export function FilesCell({ field, value, schemas }: { field: Field; value: JsonValue | undefined; schemas: ExtendedSchema[] }) {
  const ids = idsOf(value);
  const first = ids[0];
  if (first === undefined) return <span className="muted">{t.schemas.files.none}</span>;
  const file = fileOf(field, first, schemas);
  if (isThere(file) && file.small) {
    return (
      <span className="file-cell">
        <Small file={file} />
        <span className="visually-hidden">{file.name}</span>
        {ids.length > 1 && <span className="muted">{`+${number(ids.length - 1)}`}</span>}
      </span>
    );
  }
  return ids.length === 1 ? fileText(file) : t.schemas.files.count(number(ids.length));
}

/** The image of a record, the first one of its first field with images. Otherwise, `children`. */
export function RecordImage({
  fields,
  values,
  schemas,
  size = "medium",
  children,
}: {
  fields: Field[];
  values: Values;
  schemas: ExtendedSchema[];
  size?: "medium" | "large";
  children: ReactNode;
}) {
  const field = fields.find(({ type, accepts, archived_at }) => type === "file" && accepts === "images" && !archived_at);
  const first = field && idsOf(values[field.key])[0];
  const file = first === undefined ? null : fileOf(field!, first, schemas);
  const shown = isThere(file) && file.small;
  const { url } = useFileUrl(first ?? "", "small", shown);
  return shown && url ? <img className={`tile ${size} file-image`} src={url} alt="" /> : children;
}
