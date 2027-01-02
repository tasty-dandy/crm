/** Sends files for a field. The record has them once it is saved: until then, nobody sees them. */
import { useQuery } from "@tanstack/react-query";
import { type DragEvent, useContext, useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { ApiError } from "../../../api/error.ts";
import type { Field } from "../../../api/types/Field.ts";
import type { StoredFile } from "../../../api/types/StoredFile.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { messageOf } from "../../../i18n/messages.ts";
import { named } from "../../../i18n/names.ts";
import { Button } from "../../../ui/controls.tsx";
import { fileSize } from "../../../ui/format.ts";
import { Icon } from "../../../ui/Icon.tsx";
import { moved, useSorting } from "../../../ui/sorting.ts";
import { MaskedRow } from "../Masked.tsx";
import type { ExtendedSchema } from "../schema.ts";
import { type Draft, fileOf, fileText } from "../values.ts";
import { useRow } from "./content.ts";
import { detailOf, idsOf, isThere, MOST, refusedFile } from "./files.ts";
import { Opens, Small } from "./Files.tsx";
import "./files.css";

/** What browsers offer first. The server has the last word. */
const DOCUMENTS = ".pdf,.doc,.docx,.xls,.xlsx,.ppt,.pptx,.odt,.ods,.odp,.rtf,.txt,.csv";
const ACCEPT = { images: "image/*", documents: DOCUMENTS, any: `image/*,${DOCUMENTS}` };

interface Sending {
  key: number;
  file: File;
  /** What left of it, from 0 to 1. */
  part: number;
  error: unknown;
  stop: AbortController;
}

interface Props {
  field: Field;
  draft: Draft | undefined;
  onChange: (draft: Draft) => void;
  schemas: ExtendedSchema[];
  problem: string | null;
  help?: string | undefined;
}

export function FilesInput({ field, draft, onChange, schemas, problem, help }: Props) {
  const texts = t.schemas.files;
  const { api, send } = useTenant();
  const id = useId();
  const input = useRef<HTMLInputElement>(null);
  const ids = idsOf(draft as string | string[] | undefined);
  const infos = schemas.find((schema) => schema.id === field.schema_id)?.files;
  const images = field.accepts === "images";
  const known = (id: string) => fileOf(field, id, schemas);
  const nameOf = (id: string) => fileText(known(id));

  const [sendings, setSendings] = useState<Sending[]>([]);
  const made = useRef(0);
  /** One after the other. */
  const queue = useRef(Promise.resolve());
  const running = useRef(new Set<AbortController>());
  /** Those sent from here: no record has them yet. */
  const own = useRef(new Set<string>());
  /** Those that the record had when the form opened. */
  const [first] = useState(ids);

  const set = (next: string[]) => onChange(field.multiple ? next : (next[0] ?? ""));
  // An answer comes later: it is added to what the form holds then.
  const latest = useRef({ ids, set });
  useLayoutEffect(() => {
    latest.current = { ids, set };
  });
  useEffect(() => {
    const all = running.current;
    return () => {
      for (const stop of all) stop.abort();
    };
  }, []);

  /** Nobody can find it again. The server erases it by itself if this does not reach it. */
  function forget(gone: string) {
    if (!own.current.delete(gone)) return;
    api("DELETE", `/schemas/files/${gone}`).catch(() => undefined);
  }
  function add(id: string) {
    const { ids, set } = latest.current;
    if (!field.multiple) ids.forEach(forget);
    set(field.multiple ? [...ids, id] : [id]);
  }
  const drop = (key: number) => setSendings((all) => all.filter((one) => one.key !== key));
  const change = (key: number, changes: Partial<Sending>) =>
    setSendings((all) => all.map((one) => (one.key === key ? { ...one, ...changes } : one)));

  async function sendOne({ key, file, stop }: Sending) {
    if (stop.signal.aborted) return;
    try {
      const path = `/schemas/files/fields/${field.id}?${new URLSearchParams({ name: file.name })}`;
      const stored = await send<StoredFile>(path, file, (part) => change(key, { part }), stop.signal);
      if (stop.signal.aborted) return;
      own.current.add(stored.id);
      // Another answer may come at once: it has to find this one in the form.
      flushSync(() => {
        infos?.keep("file", stored);
        add(stored.id);
        drop(key);
      });
    } catch (error) {
      if (!stop.signal.aborted) change(key, { error });
    } finally {
      running.current.delete(stop);
    }
  }
  function take(files: Iterable<File>) {
    const all = [...files].slice(0, field.multiple ? undefined : 1);
    const sent = sendings.filter(({ error }) => !error).length;
    const room = field.multiple ? MOST - ids.length - sent : 1;
    const next = all.map((file, index): Sending => {
      const error =
        refusedFile(field, file) ??
        (index >= room ? new ApiError(0, "invalid", null, { reason: "too_many_items", max: MOST }) : null);
      return { key: made.current++, file, part: 0, error, stop: new AbortController() };
    });
    // What was refused before is forgotten once something else is tried.
    setSendings((now) => [...now.filter(({ error }) => !error), ...next]);
    for (const one of next.filter(({ error }) => !error)) {
      running.current.add(one.stop);
      queue.current = queue.current.then(() => sendOne(one));
    }
  }

  const waiting = sendings.some(({ error }) => !error);
  const missing = waiting ? texts.wait : field.required && ids.length === 0 ? t.reasons.required : "";
  // Saved now, the record would be without what is still on its way.
  useEffect(() => {
    const own = input.current;
    own?.setCustomValidity(missing);
    const form = own?.form;
    if (!waiting || !form) return;
    const hold = (event: Event) => {
      event.preventDefault();
      event.stopImmediatePropagation();
      own.reportValidity();
    };
    form.addEventListener("submit", hold, true);
    return () => form.removeEventListener("submit", hold, true);
  }, [missing, waiting]);

  const sorting = useSorting(ids, set, images ? "x" : "y");
  function remove(gone: string) {
    set(ids.filter((id) => id !== gone));
    forget(gone);
  }
  /** Only for the mouse: the button does the same. */
  const dropping = {
    onDragOver: (event: DragEvent) => {
      if (event.dataTransfer.types.includes("Files")) event.preventDefault();
    },
    onDrop: (event: DragEvent) => {
      if (!event.dataTransfer.types.includes("Files")) return;
      event.preventDefault();
      take(event.dataTransfer.files);
    },
  };
  const name = named(field.labels);
  const label = ids.length > 0 && !field.multiple ? (images ? texts.replaceImage : texts.replace) : images ? texts.addImage : texts.add;
  const notes = [
    help,
    texts.largest(fileSize((field.max_size ?? 0) * 1e6)),
    images && field.multiple && texts.order,
  ].filter(Boolean);
  return (
    <fieldset className="files" {...dropping}>
      <legend>
        {name}
        {!field.required && <span className="optional"> {t.common.optional}</span>}
      </legend>
      <div className={images ? "file-row" : "file-column"}>
      {ids.length > 0 && (
        <ul className={images ? "file-tiles" : "file-lines"}>
          {ids.map((id, index) => {
            const file = known(id);
            const named = nameOf(id);
            const step = (gap: number) => set(moved(ids, index, gap));
            return (
              <li key={id} {...(field.multiple && ids.length > 1 && sorting(index))}>
                {images ? (
                  <Opens file={file} className="file-tile">
                    {isThere(file) && file.small ? <Small file={file} /> : <span className="file-lost">{named}</span>}
                  </Opens>
                ) : (
                  <>
                    <Small file={file} />
                    <Opens file={file} className="link">
                      {named}
                    </Opens>
                    {isThere(file) && <span className="muted file-detail">{detailOf(file)}</span>}
                  </>
                )}
                <span className="file-tools">
                  {field.multiple && index > 0 && (
                    <button type="button" aria-label={texts.earlier(named)} onClick={() => step(index - 1)}>
                      <Icon name={images ? "left" : "arrowUp"} size={18} />
                    </button>
                  )}
                  {field.multiple && index < ids.length - 1 && (
                    <button type="button" aria-label={texts.later(named)} onClick={() => step(index + 2)}>
                      <Icon name={images ? "right" : "arrowDown"} size={18} />
                    </button>
                  )}
                  <button type="button" aria-label={t.common.removeThis(named)} onClick={() => remove(id)}>
                    <span aria-hidden="true">✕</span>
                  </button>
                </span>
              </li>
            );
          })}
        </ul>
      )}
      {(!field.multiple || ids.length < MOST) && (
        <label className={images ? "file-drop" : "button file-add"}>
          {!images && <Icon name="plus" />}
          {label}
          <input
            ref={input}
            type="file"
            className="visually-hidden"
            accept={ACCEPT[field.accepts ?? "any"]}
            multiple={field.multiple}
            aria-label={`${label} · ${name}`}
            aria-describedby={`${id}-note`}
            aria-invalid={problem ? true : undefined}
            onChange={({ target }) => {
              take(target.files ?? []);
              // The same one again, once it is corrected.
              target.value = "";
            }}
          />
        </label>
      )}
      </div>
      {sendings.length > 0 && (
        <ul className="file-sendings">
          {sendings.map(({ key, file, part, error, stop }) =>
            error ? (
              <li key={key} role="alert">
                <span>{file.name}</span>
                <span className="error">{messageOf(error)}</span>
                <button type="button" className="link" aria-label={texts.close(file.name)} onClick={() => drop(key)}>
                  <span aria-hidden="true">✕</span>
                </button>
              </li>
            ) : (
              <li key={key}>
                <span>{file.name}</span>
                <progress aria-label={texts.sending(file.name)} value={part} />
                <button
                  type="button"
                  className="link"
                  aria-label={texts.stopThis(file.name)}
                  onClick={() => {
                    stop.abort();
                    drop(key);
                  }}
                >
                  {texts.stop}
                </button>
              </li>
            ),
          )}
        </ul>
      )}
      <span id={`${id}-note`} className={problem ? "error" : "help"}>
        {problem ?? notes.join(" ")}
      </span>
      <Removed
        {...{ field, schemas }}
        taken={first.filter((id) => !ids.includes(id))}
        ids={ids}
        onBack={add}
        keep={(file) => infos?.keep("file", file)}
      />
    </fieldset>
  );
}

/** Those taken off, here or lately: they can be put back. */
function Removed({
  field,
  schemas,
  taken,
  ids,
  onBack,
  keep,
}: {
  field: Field;
  schemas: ExtendedSchema[];
  /** The record still has them, until it is saved. */
  taken: string[];
  ids: string[];
  onBack: (id: string) => void;
  keep: (file: StoredFile) => void;
}) {
  const texts = t.schemas.files;
  const { tenant, api } = useTenant();
  const row = useRow();
  const isLine = useContext(MaskedRow) === null;
  const { data = [] } = useQuery({
    queryKey: [tenant.id, "removed_files", row, field.id],
    queryFn: () => api<StoredFile[]>("GET", `/schemas/files/removed?row=${row}&field=${field.id}`),
    enabled: row !== null && !isLine,
    gcTime: 0,
  });
  const before = data.filter(({ id }) => !taken.includes(id));
  const all = [...taken.map((id) => fileOf(field, id, schemas)), ...before].filter(
    (file) => isThere(file) && !ids.includes(file.id),
  ) as StoredFile[];
  if (all.length === 0) return null;
  return (
    <details className="file-removed">
      <summary>
        {texts.removed} ({all.length})
      </summary>
      <ul className="file-lines">
        {all.map((file) => (
          <li key={file.id}>
            <Small file={file} />
            <span>{file.name}</span>
            <Button
              aria-label={texts.putBackThis(file.name)}
              onClick={() => {
                keep(file);
                onBack(file.id);
              }}
            >
              {texts.putBack}
            </Button>
          </li>
        ))}
      </ul>
    </details>
  );
}
