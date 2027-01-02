/** Says where each column of a file goes, once. */
import { useId, useState } from "react";
import { Link, useParams, useSearchParams } from "react-router";
import type { Action } from "../../api/types/Action.ts";
import type { ImportAction } from "../../api/types/ImportAction.ts";
import type { ImportColumn } from "../../api/types/ImportColumn.ts";
import type { ImportDetail } from "../../api/types/ImportDetail.ts";
import type { ImportFileAgain } from "../../api/types/ImportFileAgain.ts";
import type { ImportField } from "../../api/types/ImportField.ts";
import type { ImportInput } from "../../api/types/ImportInput.ts";
import type { ImportObject } from "../../api/types/ImportObject.ts";
import type { ImportPreset } from "../../api/types/ImportPreset.ts";
import type { ImportReading } from "../../api/types/ImportReading.ts";
import type { ImportRunPage } from "../../api/types/ImportRunPage.ts";
import type { OnExisting } from "../../api/types/OnExisting.ts";
import { ApiError } from "../../api/error.ts";
import { useAction } from "../../api/useAction.ts";
import { useMembers } from "../../core/queries.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { messageOf, problemOf, textOf } from "../../i18n/messages.ts";
import { named, ownName } from "../../i18n/names.ts";
import type { Reason } from "../../i18n/words.ts";
import {
  BackLink,
  Checkbox,
  ErrorNote,
  LoadFailure,
  Loading,
  SavingButton,
  Select,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { PresetChoice } from "../presets/useStart.tsx";
import { useSchemas } from "../schemas/queries.ts";
import { pathTo } from "../schemas/objects/place.ts";
import { importPath, IMPORTS_PATH, runPath, TRIAL } from "./address.ts";
import { FileDrop } from "./FilePicker.tsx";
import "./imports.css";
import { Value } from "./Preview.tsx";
import {
  IMPORTS,
  useFileAgain,
  useImport,
  useImportObjects,
  useImports,
  useRefreshImports,
  useTrial,
} from "./queries.ts";
import {
  DATES,
  type Fixed,
  fixableIn,
  fixedToSend,
  goneFrom,
  isAsked,
  isGivenBy,
  isNeeded,
  namesOf,
  NUMBERS,
  presetsOf,
  type Row,
  rulesFor,
  sentTo,
  winnerOver,
  withWord,
  wordsOf,
} from "./settings.ts";

export function NewImport() {
  const objects = useImportObjects();
  const imports = useImports();
  usePageTitle(t.imports.create);
  const error = objects.error ?? imports.error;
  if (!objects.data || !imports.data) {
    if (!error) return <Loading />;
    return (
      <LoadFailure
        error={error}
        retry={() => void Promise.all([objects.refetch(), imports.refetch()])}
      />
    );
  }
  const { create } = imports.data;
  if (create.off) return <p className="banner warm">{textOf(create.off as Reason)}</p>;
  return <Settings objects={objects.data} first={null} create={create} />;
}

export function EditImport() {
  const { id } = useParams();
  const objects = useImportObjects();
  const one = useImport(id!);
  const [params] = useSearchParams();
  const trial = params.get(TRIAL);
  const again = useFileAgain(trial);
  usePageTitle(one.data?.name ?? t.imports.title);
  // Its file is not kept for ever: the settings open without it.
  const gone = again.error instanceof ApiError;
  const error = objects.error ?? one.error ?? (gone ? null : again.error);
  if (!objects.data || !one.data || (trial && !again.data && !gone)) {
    if (!error) return <Loading />;
    return (
      <LoadFailure
        error={error}
        retry={() => void Promise.all([objects.refetch(), one.refetch(), trial && again.refetch()])}
      />
    );
  }
  return (
    <Settings
      key={one.data.id}
      objects={objects.data}
      first={one.data}
      create={null}
      again={again.data ?? null}
      gone={gone}
    />
  );
}

interface Props {
  objects: ImportObject[];
  /** The import that is changed. */
  first: ImportDetail | null;
  /** To make one. */
  create: Action<ImportAction> | null;
  /** The file of the trial that someone comes from: it is not sent again. */
  again?: ImportFileAgain | null;
  /** It is no longer there. */
  gone?: boolean;
}

function Settings({ objects, first, create, again = null, gone: lost = false }: Props) {
  const texts = t.imports;
  const { api, path, perform, can } = useTenant();
  const refresh = useRefreshImports();
  const send = useTrial();
  /** As it was saved last: its trial may have been refused after that. */
  const [saved, setSaved] = useState(first);
  const [name, setName] = useState(first?.name ?? "");
  const [target, setTarget] = useState(first?.object ?? objects[0]?.name ?? "");
  const [onExisting, setOnExisting] = useState<OnExisting>(first?.settings.on_existing ?? "update");
  const [rows, setRows] = useState<Row[]>(
    () =>
      (again && rowsOf(again.reading)) ??
      first?.settings.columns.map((column) => ({ column, read: null })) ??
      [],
  );
  const [fixed, setFixed] = useState<Fixed>(first?.settings.fixed ?? {});
  const [preset, setPreset] = useState(first?.settings.preset ?? null);
  const [file, setFile] = useState<File | null>(null);
  const [reading, setReading] = useState<ImportReading | null>(again?.reading ?? null);
  const [refused, setRefused] = useState<string | null>(null);
  const [changed, setChanged] = useState(false);
  const object = objects.find((one) => one.name === target);
  // As the server has it now: someone can delete it meanwhile.
  const current = (first ?? saved)?.preset ?? null;
  const presets = object ? presetsOf(object, current) : [];
  const chosen = presets.find(({ id }) => id === preset) ?? null;

  const read = useAction({
    mutationFn: ({ file, object, sheet }: { file: File; object: string; sheet: string | null }) => {
      const query = new URLSearchParams({ object });
      if (sheet !== null) query.set("sheet", sheet);
      if (saved) query.set("import", saved.id);
      return api<ImportReading>("POST", `${IMPORTS}/read?${query}`, file);
    },
    onDone: (found) => {
      setReading(found);
      setRows(rowsOf(found));
      setChanged(true);
    },
  });
  const take = (taken: File) => {
    setRefused(null);
    setFile(taken);
    setReading(null);
    if (!name.trim()) setName(taken.name.replace(/\.\w+$/, ""));
    read.mutate({ file: taken, object: target, sheet: null });
  };

  /** Tries the file that was dropped, or the one of the trial again. */
  const tried = (one: ImportDetail) => {
    if (file) return reading ? send(one, file) : null;
    const action = again?.actions.find(({ key }) => key === "again");
    if (!again || !action) return null;
    return perform<ImportRunPage>(action, "POST", `${IMPORTS}/runs/${again.id}/again`);
  };

  const unsaved = useUnsavedChanges(changed, null);
  const save = useAction({
    mutationFn: async () => {
      const input: ImportInput = {
        name,
        object: target,
        // The one of a trial that is tried again stays.
        sheet: file && reading ? sheetOf(reading) : (saved?.settings.sheet ?? null),
        on_existing: onExisting,
        columns: rows.map(({ column }) => column),
        fixed: object ? fixedToSend(object, rows, fixed) : fixed,
        preset,
        version: saved?.version ?? null,
      };
      const edit = saved?.actions.find(({ key }) => key === "edit");
      const one = saved
        ? await perform<ImportDetail>(edit!, "PUT", `${IMPORTS}/${saved.id}`, input)
        : await perform<ImportDetail>(create!, "POST", IMPORTS, input);
      setSaved(one);
      const run = await tried(one);
      return path(run ? runPath(run.id) : importPath(one.id));
    },
    onSuccess: () => refresh(),
    onDone: (next) => {
      unsaved.release();
      unsaved.leave(next, { replace: true });
    },
  });
  const change = (at: number, row: Row) => {
    save.reset();
    setChanged(true);
    setRows(rows.map((one, index) => (index === at ? row : one)));
  };

  const gone = saved && reading ? goneFrom(saved.settings.columns, rows) : [];
  const field = save.error instanceof ApiError ? save.error.field : null;
  const atRow = field?.startsWith("columns[") ? Number.parseInt(field.slice(8), 10) : null;
  const readProblem = refused ?? (read.error && messageOf(read.error));
  const ready = object !== undefined && rows.length > 0 && !read.isPending;
  return (
    <div className="stack">
      <BackLink to={path(saved ? importPath(saved.id) : IMPORTS_PATH)}>
        {saved?.name ?? texts.title}
      </BackLink>
      <div>
        <h1>{first ? texts.settingsOf(first.name) : texts.create}</h1>
        <p className="muted">{texts.settingsIntro}</p>
      </div>
      <form
        className="stack"
        onSubmit={(event) => {
          event.preventDefault();
          if (ready) save.mutate();
        }}
      >
        <section className="card stack tight">
          <div className="import-head">
            <TextInput
              label={texts.name}
              required
              autoComplete="off"
              value={name}
              onChange={(value) => {
                setName(value);
                setChanged(true);
              }}
              error={problemOf(save.error, "name")}
            />
            <Select
              label={texts.fills}
              value={target}
              // An import keeps the object that it was made for.
              disabled={saved !== null || read.isPending}
              onChange={(value) => {
                setTarget(value);
                setChanged(true);
                setRows([]);
                setFixed({});
                setPreset(null);
                if (file) read.mutate({ file, object: value, sheet: reading?.sheet ?? null });
              }}
              options={objects.map((one) => ({ value: one.name, label: ownName(one.plurals) }))}
              error={problemOf(save.error, "object")}
            />
          </div>
          <FileDrop
            onPick={take}
            onRefused={setRefused}
            busy={read.isPending}
            {...((file || again) && { name: file?.name ?? (again!.file || texts.unnamed) })}
          />
          {lost && !file && <p className="banner warm">{texts.fileGone}</p>}
          {reading && reading.sheets.length > 1 && (
            <Select
              label={texts.sheet}
              help={texts.sheetHelp}
              value={reading.sheet ?? ""}
              disabled={read.isPending}
              onChange={(sheet) => read.mutate({ file: file!, object: target, sheet })}
              options={reading.sheets.map((one) => ({ value: one, label: one }))}
            />
          )}
          {readProblem && (
            <p className="banner alert" role="alert">
              {readProblem}
            </p>
          )}
          {gone.length > 0 && <p className="banner warm">{texts.gone(gone)}</p>}
          {object?.people && <p className="banner info">{texts.anonymised}</p>}
        </section>
        {object && rows.length > 0 && (
          <>
            <section className="card table-card import-columns">
              <table aria-label={texts.columns}>
                <thead>
                  <tr>
                    <th scope="col">{texts.column}</th>
                    <th scope="col">{texts.example}</th>
                    <th scope="col">{texts.goesTo}</th>
                  </tr>
                </thead>
                <tbody>
                  {rows.map((row, at) => (
                    <ColumnRow
                      key={row.column.name}
                      row={row}
                      object={object}
                      taken={rows
                        .filter((one) => one !== row)
                        .flatMap(({ column }) => column.field ?? [])}
                      updates={onExisting === "update"}
                      error={atRow === at ? messageOf(save.error) : null}
                      onChange={(next) => change(at, next)}
                    />
                  ))}
                </tbody>
              </table>
            </section>
            <ForAll
              object={object}
              rows={rows}
              fixed={fixed}
              presets={presets}
              preset={chosen}
              gone={chosen ? null : preset}
              error={problemOf(save.error, "fixed")}
              presetError={problemOf(save.error, "preset")}
              onChoose={(next) => {
                save.reset();
                setPreset(next?.id ?? null);
                setChanged(true);
              }}
              onChange={(next) => {
                save.reset();
                setFixed(next);
                setChanged(true);
              }}
            />
            <Duplicates
              object={object}
              rows={rows}
              fixed={fixed}
              preset={chosen}
              settles={can("schemas.write")}
              value={onExisting}
              onChange={(value) => {
                setOnExisting(value);
                setChanged(true);
              }}
            />
          </>
        )}
        {atRow === null && !SHOWN.includes(field ?? "") && <ErrorNote error={save.error} />}
        <div className="row end">
          <Link className="button" to={path(saved ? importPath(saved.id) : IMPORTS_PATH)}>
            {t.common.cancel}
          </Link>
          <SavingButton busy={save.isPending} idle={!ready}>
            {reading || !saved ? texts.saveAndTry : t.common.save}
          </SavingButton>
        </div>
      </form>
      {unsaved.dialog}
    </div>
  );
}

/** Told where they are. */
const SHOWN = ["name", "object", "fixed", "preset"];

const rowsOf = ({ columns }: ImportReading): Row[] =>
  columns.map((one) => ({ column: one.proposed, read: one }));

/** The only one of a file needs no name: the next file can have another one. */
const sheetOf = ({ sheets, sheet }: ImportReading) => (sheets.length > 1 ? sheet : null);

function ColumnRow({
  row,
  object,
  taken,
  updates,
  error,
  onChange,
}: {
  row: Row;
  object: ImportObject;
  /** Fields that other columns fill. */
  taken: string[];
  updates: boolean;
  error: string | null;
  onChange: (row: Row) => void;
}) {
  const texts = t.imports;
  const problem = useId();
  const { column, read } = row;
  const field = object.fields.find((one) => one.field === column.field);
  const free = object.fields.filter((one) => !taken.includes(one.field));
  return (
    <tr>
      <th scope="row">
        <strong>{column.name}</strong>
      </th>
      <td data-label={texts.example}>{read?.examples[0] ?? "–"}</td>
      <td data-label={texts.goesTo}>
        <div className="import-target">
          <select
            aria-label={texts.goesToOf(column.name)}
            aria-describedby={error ? problem : undefined}
            aria-invalid={error ? true : undefined}
            value={column.field ?? ""}
            onChange={({ target }) =>
              onChange(sentTo(row, object.fields.find((one) => one.field === target.value)))
            }
          >
            <option value="">{texts.nowhere}</option>
            {column.field && !field && <option value={column.field}>{texts.goneField}</option>}
            {free.map((one) => (
              <option key={one.field} value={one.field}>
                {named(one.labels)}
                {one.required ? ` (${t.common.required.toLowerCase()})` : ""}
              </option>
            ))}
          </select>
          {error && (
            <p id={problem} className="error" role="alert">
              {error}
            </p>
          )}
          {field && (
            <Details
              row={row}
              field={field}
              updates={updates}
              onChange={(next) => onChange({ ...row, column: next })}
            />
          )}
        </div>
      </td>
    </tr>
  );
}

/** How the cells of a column are read, by type of its field. */
function Details({
  row,
  field,
  updates,
  onChange,
}: {
  row: Row;
  field: ImportField;
  updates: boolean;
  onChange: (column: ImportColumn) => void;
}) {
  const texts = t.imports;
  const { column } = row;
  const words = wordsOf(row, field);
  const forms = field.type === "date" ? DATES : field.type === "number" ? NUMBERS : [];
  const values =
    field.type === "boolean"
      ? [
          { value: "true", label: t.common.yes },
          { value: "false", label: t.common.no },
        ]
      : field.values.map(({ key, labels }) => ({ value: key, label: named(labels) }));
  return (
    <>
      {forms.length > 0 && (
        <Select
          label={field.type === "date" ? texts.dateForm : texts.numberForm}
          value={column.form ?? forms[0]!}
          onChange={(form) => onChange({ ...column, form: forms.find((one) => one === form)! })}
          options={forms.map((form) => ({ value: form, label: texts.forms[form] }))}
        />
      )}
      {field.type === "link" && (
        <Select
          label={texts.foundBy}
          help={texts.foundByHelp}
          value={column.by ?? ""}
          onChange={(by) => onChange({ ...column, by })}
          options={field.by.map(({ key, labels }) => ({ value: key, label: named(labels) }))}
        />
      )}
      {words.length > 0 && (
        <fieldset className="import-words">
          <legend>{texts.words}</legend>
          {words.map((word) => (
            <label key={word}>
              <span>{texts.word(word)}</span>
              <select
                value={column.words[word] ?? ""}
                onChange={({ target }) => onChange(withWord(column, word, target.value))}
              >
                <option value="">{texts.noWord}</option>
                {values.map(({ value, label }) => (
                  <option key={value} value={value}>
                    {label}
                  </option>
                ))}
              </select>
            </label>
          ))}
        </fieldset>
      )}
      {updates && field.clears && (
        <Checkbox
          label={texts.clear}
          checked={column.clear}
          onChange={(clear) => onChange({ ...column, clear })}
        />
      )}
    </>
  );
}

/** What the file does not say of the records that it makes: once, for all of them. */
function ForAll({
  object,
  rows,
  fixed,
  presets,
  preset,
  gone,
  error,
  presetError,
  onChoose,
  onChange,
}: {
  object: ImportObject;
  rows: Row[];
  fixed: Fixed;
  presets: ImportPreset[];
  preset: ImportPreset | null;
  /** The id of the one that was chosen, and deleted since. */
  gone: string | null;
  error: string | null;
  presetError: string | null;
  onChoose: (preset: ImportPreset | null) => void;
  onChange: (fixed: Fixed) => void;
}) {
  const texts = t.imports.forAll;
  const title = useId();
  const members = useMembers().data ?? [];
  const fields = fixableIn(object, rows);
  const isShown = (field: ImportField) => isAsked(field) || fixed[field.field] !== undefined;
  const [shown, others] = [fields.filter(isShown), fields.filter((field) => !isShown(field))];
  if (fields.length === 0 && presets.length === 0 && !gone) return null;
  const emptyOf = (field: ImportField) => {
    if (isGivenBy(preset, field)) return texts.asPreset;
    return field.type === "link" ? t.records.noOwner : texts.nothing;
  };
  const optionsOf = (field: ImportField) => {
    const all =
      field.type === "link"
        ? members
            .filter(({ id, active }) => active || id === fixed[field.field])
            .map(({ id, name, active }) => ({
              value: id,
              label: active ? name : t.records.accessClosed(name),
            }))
        : field.values.map(({ key, labels }) => ({ value: key, label: named(labels) }));
    const now = fixed[field.field];
    const isGone = now && !all.some(({ value }) => value === now);
    return [
      { value: "", label: emptyOf(field) },
      ...(isGone ? [{ value: now, label: texts.gone, withdrawn: true as const }] : []),
      ...all,
    ];
  };
  return (
    <section className="card stack tight" aria-labelledby={title}>
      <div>
        <h2 id={title}>{texts.title}</h2>
        <p className="muted">{texts.help}</p>
      </div>
      {(presets.length > 0 || gone) && (
        <div className="import-head">
          <PresetChoice
            presets={presets}
            chosen={preset}
            gone={gone}
            onChoose={onChoose}
            help={texts.presetHelp}
            error={gone ? textOf({ reason: "preset_gone" }) : presetError}
          />
          {preset && <OfPreset preset={preset} object={object} rows={rows} fixed={fixed} />}
        </div>
      )}
      <div className="import-head">
        {shown.map((field) => (
          <Select
            key={field.field}
            label={named(field.labels)}
            optional={!field.required && !isNeeded(field.field)}
            value={fixed[field.field] ?? ""}
            onChange={(value) => onChange({ ...fixed, [field.field]: value })}
            options={optionsOf(field)}
          />
        ))}
        {others.length > 0 && (
          <Select
            label={texts.add}
            value=""
            onChange={(field) => field && onChange({ ...fixed, [field]: "" })}
            options={[
              { value: "", label: texts.choose },
              ...others.map(({ field, labels }) => ({ value: field, label: named(labels) })),
            ]}
          />
        )}
      </div>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}

/** What the chosen preset gives to the new records, and what wins over it. */
function OfPreset({
  preset,
  object,
  rows,
  fixed,
}: {
  preset: ImportPreset;
  object: ImportObject;
  rows: Row[];
  fixed: Fixed;
}) {
  const texts = t.imports.forAll;
  const title = useId();
  const schemas = useSchemas();
  if (preset.fields.length === 0) return <p className="muted">{texts.presetEmpty}</p>;
  if (!schemas.data) {
    if (!schemas.error) return <Loading />;
    return <LoadFailure error={schemas.error} retry={() => void schemas.refetch()} />;
  }
  const schema = schemas.data.find(({ target }) => target === object.target);
  return (
    <div className="stack tight">
      <h3 id={title}>{texts.presetFills}</h3>
      <ul className="import-preset" aria-labelledby={title}>
        {preset.fields.map((told) => {
          const winner = winnerOver(told, rows, fixed);
          const field = schema?.fields.find(({ key }) => `extended.${key}` === told.field);
          return (
            <li key={told.field}>
              <strong>{named(told.labels)}</strong>
              <span>
                {winner ? (
                  <span className="muted">
                    {winner === "fixed" ? texts.byChoice : texts.byColumn(winner.column)}
                  </span>
                ) : told.withdrawn ? (
                  <span className="error">{texts.withdrawn}</span>
                ) : (
                  <>
                    <Value
                      told={{ hidden: false, words: told.words }}
                      field={field}
                      value={told.value}
                      schemas={schemas.data}
                    />{" "}
                    {told.copied && <small className="muted">{texts.copied}</small>}
                  </>
                )}
              </span>
            </li>
          );
        })}
      </ul>
    </div>
  );
}

/** Which rules tell a record that is already there, and what becomes of it. */
function Duplicates({
  object,
  rows,
  fixed,
  preset,
  settles,
  value,
  onChange,
}: {
  object: ImportObject;
  rows: Row[];
  fixed: Fixed;
  preset: ImportPreset | null;
  /** The person can add a rule. */
  settles: boolean;
  value: OnExisting;
  onChange: (value: OnExisting) => void;
}) {
  const texts = t.imports.duplicates;
  const { path } = useTenant();
  const filled = rulesFor(object, rows, fixed, preset);
  const all = object.rules.filter(({ sure }) => sure);
  const rules = filled.filter(({ sure }) => sure);
  const near = filled.filter(({ sure }) => !sure);
  const warned = near.length > 0 && <p>{texts.near(namesOf(near))}</p>;
  if (rules.length === 0) {
    return (
      <div className="banner warm">
        <div>
          <strong>{texts.title}</strong>{" "}
          {all.length === 0
            ? texts.noRule(ownName(object.plurals))
            : texts.noColumn(namesOf(all))}{" "}
          {settles ? (
            <Link className="link" to={path(pathTo(object.name))}>
              {texts.addOne}
            </Link>
          ) : (
            texts.askOne
          )}
          {warned}
        </div>
      </div>
    );
  }
  return (
    <section className="card stack tight">
      <p>
        <strong>{texts.title}</strong>{" "}
        {texts.rules(namesOf(rules), ownName(object.names))}
      </p>
      {warned}
      <Select
        label={texts.exists}
        value={value}
        onChange={(chosen) => onChange(chosen === "keep" ? "keep" : "update")}
        options={[
          { value: "update", label: t.imports.onExisting.update },
          { value: "keep", label: t.imports.onExisting.keep },
        ]}
      />
    </section>
  );
}
