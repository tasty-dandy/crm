import { useEffect, useRef } from "react";
import { useSearchParams } from "react-router";
import type { Field } from "../../api/types/Field.ts";
import type { ImportRunPage } from "../../api/types/ImportRunPage.ts";
import type { ImportTriedField } from "../../api/types/ImportTriedField.ts";
import type { ImportTriedRow } from "../../api/types/ImportTriedRow.ts";
import type { ImportTriedSummary } from "../../api/types/ImportTriedSummary.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import { ApiError } from "../../api/error.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { number as written } from "../../i18n/words.ts";
import { Button, LoadFailure, Loading, Select } from "../../ui/controls.tsx";
import { SearchBox } from "../records/SearchBox.tsx";
import { FieldText, ToRecord } from "../schemas/FieldText.tsx";
import { useSchemas } from "../schemas/queries.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { isObject } from "../schemas/values.ts";
import { Pages } from "../../ui/Pages.tsx";
import { isUnderway, PAGE, useTriedChanges, useTriedRow, useTriedRows } from "./queries.ts";
import { isPreviewed, type Previewed } from "./told.ts";

/** In the address of the page, beside those of the refused rows. */
const [SHOWN, FIELD, SEARCH, ROW, PAGE_OF] = ["apercu", "champ", "mot", "fiche", "suite"] as const;
type Changes = Partial<Record<typeof SHOWN | typeof FIELD | typeof SEARCH | typeof ROW | typeof PAGE_OF, string | null>>;

/** What of the preview is looked at: nothing until someone asks for it. */
export function usePreview() {
  const [params, setParams] = useSearchParams();
  const show = (changes: Changes) =>
    setParams(
      (current) => {
        for (const [name, value] of Object.entries(changes)) {
          if (value) current.set(name, value);
          else current.delete(name);
        }
        return current;
      },
      { replace: true, preventScrollReset: true },
    );
  const shown = params.get(SHOWN);
  return {
    shown: isPreviewed(shown) ? shown : null,
    field: params.get(FIELD),
    search: params.get(SEARCH) ?? "",
    row: Number(params.get(ROW)) || null,
    page: Math.max(0, Math.trunc(Number(params.get(PAGE_OF))) || 0),
    show,
    /** Another list: it starts again, without the record that was open. */
    look: (changes: Changes) => show({ [PAGE_OF]: null, [ROW]: null, ...changes }),
  };
}

/** The records as they will be: what the trial of a file would make of each of them. */
export function Preview({ run, shown }: { run: ImportRunPage; shown: Previewed }) {
  const texts = t.imports.preview;
  const { field, search, row, page, show, look } = usePreview();
  const changes = useTriedChanges(run);
  const rows = useTriedRows(run, { shown, field, search, page });
  return (
    <section id="apercu" className="card stack tight" aria-labelledby="import-preview">
      <div>
        <h2 id="import-preview">{texts.title}</h2>
        <p className="muted">{isUnderway(run) ? texts.soFar : texts.intro}</p>
      </div>
      <div className="import-filters">
        <Select
          label={texts.show}
          value={field ? `${FIELD}:${field}` : shown}
          onChange={(value) => {
            const key = value.startsWith(`${FIELD}:`) ? value.slice(FIELD.length + 1) : null;
            look({ [SHOWN]: key ? "updated" : value, [FIELD]: key });
          }}
          options={[
            { value: "all", label: texts.all },
            { value: "created", label: texts.created },
            { value: "updated", label: texts.updated },
            { value: "unchanged", label: texts.unchanged },
            ...(changes.data ?? []).map(({ key, labels, rows }) => ({
              value: `${FIELD}:${key}`,
              label: texts.changing(named(labels), rows),
            })),
          ]}
        />
        <SearchBox
          label={texts.search}
          value={search}
          onChange={(text) => look({ [SEARCH]: text || null })}
        />
      </div>
      <div className={row ? "import-explorer open" : "import-explorer"}>
        <div className="stack tight import-list">
          {rows.data ? (
            <Rows
              rows={rows.data.rows}
              opened={row}
              onOpen={(number) => show({ [ROW]: String(number) })}
            />
          ) : rows.error ? (
            <LoadFailure error={rows.error} retry={() => void rows.refetch()} />
          ) : (
            <Loading />
          )}
          <Pages
            size={PAGE}
            page={page}
            total={rows.data?.total ?? 0}
            onChange={(next) => show({ [PAGE_OF]: next ? String(next) : null })}
          />
        </div>
        {row && <Opened key={row} run={run} number={row} onClose={() => show({ [ROW]: null })} />}
      </div>
    </section>
  );
}

const nameOf = ({ name }: ImportTriedSummary) => name ?? t.imports.preview.unseen;

function Outcome({ row: { state, changes } }: { row: ImportTriedSummary }) {
  const texts = t.imports.preview;
  if (state === "created") return <span className="chip customer">{texts.isNew}</span>;
  if (changes === 0) return <span className="chip inactive">{texts.noChange}</span>;
  return <span className="chip primary">{texts.changes(changes)}</span>;
}

function Rows({
  rows,
  opened,
  onOpen,
}: {
  rows: ImportTriedSummary[];
  opened: number | null;
  onOpen: (number: number) => void;
}) {
  const texts = t.imports;
  if (rows.length === 0) return <p className="muted">{texts.refusals.noneFound}</p>;
  return (
    <div className="table-card import-refusals">
      <table aria-label={texts.preview.title}>
        <thead>
          <tr>
            <th scope="col">{texts.row}</th>
            <th scope="col">{texts.preview.record}</th>
            <th scope="col">{texts.preview.result}</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={row.number} className="opens" aria-current={row.number === opened || undefined}>
              <th scope="row">
                <button
                  type="button"
                  className="opener"
                  aria-label={texts.refusals.open(row.number)}
                  onClick={() => onOpen(row.number)}
                >
                  <span className="import-row">{texts.row} </span>
                  {written(row.number)}
                </button>
              </th>
              <td>{row.name ?? <span className="muted">{nameOf(row)}</span>}</td>
              <td>
                <div className="chips">
                  <Outcome row={row} />
                  {row.changed_since && (
                    <span className="chip to-change">{texts.preview.changedSince}</span>
                  )}
                </div>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function Opened({
  run,
  number,
  onClose,
}: {
  run: ImportRunPage;
  number: number;
  onClose: () => void;
}) {
  const texts = t.imports.preview;
  const row = useTriedRow(run, number);
  const schemas = useSchemas();
  const title = useRef<HTMLHeadingElement>(null);
  // On a phone, it takes the place of the list.
  useEffect(() => title.current?.focus(), []);
  const error = row.error ?? schemas.error;
  return (
    <section className="import-opened stack tight" aria-labelledby="import-tried">
      <div className="row apart">
        <h3 id="import-tried" ref={title} tabIndex={-1}>
          {row.data ? texts.opened(nameOf(row.data), number) : t.imports.refusals.row(number)}
        </h3>
        <Button onClick={onClose}>{t.imports.refusals.backToRows}</Button>
      </div>
      {row.data && schemas.data ? (
        <Fields row={row.data} target={run.target} schemas={schemas.data} />
      ) : error instanceof ApiError && error.status === 404 ? (
        <p>{texts.gone}</p>
      ) : error ? (
        <LoadFailure
          error={error}
          retry={() => void Promise.all([row.refetch(), schemas.refetch()])}
        />
      ) : (
        <Loading />
      )}
    </section>
  );
}

function Fields({
  row,
  target,
  schemas,
}: {
  row: ImportTriedRow;
  /** What has the properties of its records. */
  target: string | null;
  schemas: ExtendedSchema[];
}) {
  const texts = t.imports.preview;
  const schema = schemas.find((one) => one.target === target);
  const isNew = row.state === "created";
  if (row.fields.length === 0) return <p className="muted">{texts.unseen}</p>;
  return (
    <>
      <div className="chips">
        <Outcome row={row} />
      </div>
      {row.changed_since && <p className="banner warm">{texts.changedHelp}</p>}
      <div className="table-card import-tried">
        <table>
          <thead>
            <tr>
              <th scope="col">{texts.field}</th>
              {!isNew && <th scope="col">{texts.today}</th>}
              <th scope="col">{texts.after}</th>
            </tr>
          </thead>
          <tbody>
            {row.fields.map((told) => {
              const field = schema?.fields.find(({ key }) => `extended.${key}` === told.field);
              const shown = (value: JsonValue) => (
                <Value told={told} field={field} value={value} schemas={schemas} />
              );
              return (
                <tr key={told.field} className={told.changed ? "changed" : undefined}>
                  <th scope="row">
                    {named(told.labels)}
                    {told.changed && <span className="visually-hidden"> {texts.isChanged}</span>}
                  </th>
                  {!isNew && <td data-label={texts.today}>{shown(told.before)}</td>}
                  <td data-label={isNew ? undefined : texts.after}>
                    {shown(told.after)}{" "}
                    {told.needs_approval && (
                      <span className="chip to-change">{texts.needsApproval}</span>
                    )}{" "}
                    {told.column === null && <small className="muted">{texts.notInFile}</small>}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      {row.record && target && (
        <p>
          <ToRecord target={target} id={row.record}>
            {texts.openNow}
          </ToRecord>
        </p>
      )}
    </>
  );
}

/** As on the record, but for a masked value: it is not shown whole from here. */
export function Value({
  told: { hidden, words },
  field,
  value,
  schemas,
}: {
  told: Pick<ImportTriedField, "hidden" | "words">;
  /** `undefined` for those that the CRM has by itself. */
  field: Field | undefined;
  value: JsonValue;
  schemas: ExtendedSchema[];
}) {
  if (hidden) return <span className="muted">{t.imports.refusals.hidden}</span>;
  if (value === null) return <span className="muted">{t.common.notFilled}</span>;
  if (!field || field.type === "link") {
    const all = Array.isArray(value) ? value : [value];
    return all.map((one, index) => (
      // Never reordered here.
      // oxlint-disable-next-line react/no-array-index-key
      <span key={index}>
        {index > 0 && ", "}
        {!isObject(one) ? (
          wordOf(one, words)
        ) : field ? (
          <ToRecord target={field.target!} id={String(one["id"])}>
            {String(one["name"])}
          </ToRecord>
        ) : (
          String(one["name"])
        )}
      </span>
    ));
  }
  if (field.masked) return String(value);
  return <FieldText field={field} value={value} schemas={schemas} />;
}

/** A yes or a no, the name of a value of a list or of a country, or the text itself. */
function wordOf(value: JsonValue, words: ImportTriedField["words"]): string {
  if (typeof value === "boolean") return value ? t.common.yes : t.common.no;
  const name = words[String(value)];
  return name ? named(name) : String(value);
}
