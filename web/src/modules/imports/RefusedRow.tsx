import { useEffect, useId, useRef, useState } from "react";
import { Link } from "react-router";
import type { Action } from "../../api/types/Action.ts";
import type { ImportCorrection } from "../../api/types/ImportCorrection.ts";
import type { ImportLesson } from "../../api/types/ImportLesson.ts";
import type { ImportRowAction } from "../../api/types/ImportRowAction.ts";
import type { ImportRowColumn } from "../../api/types/ImportRowColumn.ts";
import type { ImportRowInput } from "../../api/types/ImportRowInput.ts";
import type { ImportRowPage } from "../../api/types/ImportRowPage.ts";
import type { ImportRowProblem } from "../../api/types/ImportRowProblem.ts";
import type { ImportRunPage } from "../../api/types/ImportRunPage.ts";
import type { ImportSettled } from "../../api/types/ImportSettled.ts";
import type { ImportWordToLearn } from "../../api/types/ImportWordToLearn.ts";
import { ApiError, isRefused } from "../../api/error.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { messageOf, textOf } from "../../i18n/messages.ts";
import { named, ownName } from "../../i18n/names.ts";
import type { Reason } from "../../i18n/words.ts";
import { Button, Dialog, ErrorNote, LoadFailure, Loading, Select } from "../../ui/controls.tsx";
import { moment } from "../../ui/format.ts";
import { ToRecord } from "../schemas/FieldText.tsx";
import { pathTo } from "../schemas/objects/place.ts";
import { refusalsOf, useRefreshImports, useRefusedRow } from "./queries.ts";

/** What someone typed instead of what the file has, by title. */
export type Drafts = Record<string, string>;

interface Props {
  run: ImportRunPage;
  number: number;
  drafts: Drafts;
  onDraft: (drafts: Drafts) => void;
  /** `said`: what became of it, when it is not refused any more. */
  onSettled: (said?: string) => void;
  onClose: () => void;
}

/** A refused row, with all that the file has in it: to understand it, and to settle it. */
export function RefusedRow(props: Props) {
  const { run, number, onClose } = props;
  const texts = t.imports.refusals;
  const row = useRefusedRow(run, number);
  const title = useRef<HTMLHeadingElement>(null);
  // On a phone, it takes the place of the list.
  useEffect(() => title.current?.focus(), []);
  return (
    <section className="import-opened stack tight" aria-labelledby="import-opened">
      <div className="row apart">
        <h3 id="import-opened" ref={title} tabIndex={-1}>
          {texts.row(number)}
        </h3>
        <Button onClick={onClose}>{texts.backToRows}</Button>
      </div>
      {row.data ? (
        <Opened {...props} row={row.data} />
      ) : row.error ? (
        row.error instanceof ApiError && row.error.status === 404 ? (
          <p>{texts.gone}</p>
        ) : (
          <LoadFailure error={row.error} retry={() => void row.refetch()} />
        )
      ) : (
        <Loading />
      )}
    </section>
  );
}

function Opened({ run, row, drafts, onDraft, onSettled, onClose }: Props & { row: ImportRowPage }) {
  const texts = t.imports.refusals;
  const { perform } = useTenant();
  const refresh = useRefreshImports();
  const [abandoning, setAbandoning] = useState(false);
  const [still, setStill] = useState(false);
  const actionOf = (key: ImportRowAction) => row.actions.find((one) => one.key === key);
  const [correct, abandon, learn] = [actionOf("correct"), actionOf("abandon"), actionOf("learn")];
  const address = `${refusalsOf(run)}/rows/${row.number}`;
  const correcting = useAction({
    mutationFn: (confirmed: boolean) => {
      const correction: ImportCorrection = { cells: drafts, confirmed };
      return perform<ImportSettled>(correct!, "PUT", address, correction);
    },
    onMutate: () => setStill(false),
    onSuccess: async ({ entered, alike, record }) => {
      setStill(!entered && !alike);
      // Before anything is read again: it is not there any more.
      const said = entered
        ? texts.hasEntered(row.number, record?.name ?? null)
        : alike
          ? t.imports.alike.nowAside(row.number)
          : undefined;
      onSettled(said);
      await refresh();
    },
  });
  const changed = isRefused(correcting.error, "confirm_changed");
  const words = row.columns.flatMap(({ name, input }) =>
    input?.word ? [{ column: name, input, word: input.word }] : [],
  );
  return (
    <form
      className="stack tight"
      onSubmit={(event) => {
        event.preventDefault();
        correcting.mutate(false);
      }}
    >
      {row.state === "abandoned" && (
        <p>
          <span className="chip to-change">{texts.isAbandoned}</span>{" "}
          <span className="muted">
            {row.abandoned_at &&
              t.imports.sentBy(moment(row.abandoned_at), row.abandoned_by ?? t.imports.someone)}
          </span>
        </p>
      )}
      {still && (
        <p className="banner alert" role="alert">
          {texts.stillWrong}
        </p>
      )}
      {row.problems.length > 0 && (
        <div className="banner alert">
          <ul>
            {row.problems.map((problem) => (
              <Problem key={problem.text} problem={problem} />
            ))}
          </ul>
        </div>
      )}
      {row.emptied ? (
        <Emptied row={row} />
      ) : (
        <Cells
          columns={row.columns}
          drafts={drafts}
          onDraft={onDraft}
          settles={Boolean(correct && !correct.off)}
          error={correcting.error}
        />
      )}
      {learn &&
        words.map(({ column, input, word }) => (
          <Word
            key={column}
            run={run}
            action={learn}
            column={column}
            input={input}
            word={word}
            onStart={onClose}
          />
        ))}
      {correct?.off && <p className="muted">{textOf(correct.off as Reason)}</p>}
      {!changed && <ErrorNote error={correcting.error} />}
      <div className="row end">
        {abandon && (
          <Button writes idle={Boolean(abandon.off)} onClick={() => setAbandoning(true)}>
            {ownName(abandon.names)}
          </Button>
        )}
        {correct && (
          <Button primary type="submit" idle={Boolean(correct.off)} busy={correcting.isPending}>
            {ownName(correct.names)}
          </Button>
        )}
      </div>
      {changed && (
        <Dialog title={texts.changedTitle} onClose={correcting.reset}>
          <p>{messageOf(correcting.error)}</p>
          <p>{texts.changedHelp}</p>
          <div className="row end">
            <Button onClick={correcting.reset}>{t.common.cancel}</Button>
            <Button primary writes onClick={() => correcting.mutate(true)}>
              {texts.importAnyway}
            </Button>
          </div>
        </Dialog>
      )}
      {abandoning && abandon && (
        <Abandon
          number={row.number}
          address={address}
          action={abandon}
          onClose={() => setAbandoning(false)}
          onDone={() => onSettled(texts.wasAbandoned(row.number))}
        />
      )}
    </form>
  );
}

/** What is wrong, with the other records that it is about. */
function Problem({ problem: { text, records } }: { problem: ImportRowProblem }) {
  return (
    <li>
      {text}
      {records.map(({ target, id, name }) => (
        <span key={id} className="import-record">
          {" "}
          <ToRecord target={target} id={id}>
            {t.imports.refusals.openRecord(name)}
          </ToRecord>
        </span>
      ))}
    </li>
  );
}

/** Once what it held is no longer kept. */
function Emptied({ row }: { row: ImportRowPage }) {
  const wrong = row.columns.filter(({ problems }) => problems.length > 0);
  return (
    <>
      <ul>
        {wrong.map(({ name, problems }) => (
          <li key={name}>
            {name}
            {t.common.colon}
            {problems.map(({ text }) => text).join(", ")}
          </li>
        ))}
      </ul>
      {row.state === "abandoned" && <p className="muted">{t.reasons.row_emptied}</p>}
    </>
  );
}

/** What the file has in a row, when nothing of it can be corrected here. */
export const CellsRead = ({ columns }: { columns: ImportRowColumn[] }) => (
  <Cells columns={columns} drafts={{}} onDraft={() => {}} settles={false} error={null} />
);

function Cells({
  columns,
  drafts,
  onDraft,
  settles,
  error,
}: {
  columns: ImportRowColumn[];
  drafts: Drafts;
  onDraft: (drafts: Drafts) => void;
  settles: boolean;
  error: unknown;
}) {
  const texts = t.imports.refusals;
  /** Typing again what the file has is no correction. */
  const change = (name: string, value: string, before: string) => {
    const { [name]: _, ...others } = drafts;
    onDraft(value === before ? others : { ...others, [name]: value });
  };
  return (
    <div className="table-card import-cells">
      <table>
        <thead>
          <tr>
            <th scope="col">{texts.column}</th>
            <th scope="col">{texts.inFile}</th>
          </tr>
        </thead>
        <tbody>
          {columns.map((column) => (
            <tr key={column.name} className={column.problems.length > 0 ? "wrong" : undefined}>
              <th scope="row">{column.name}</th>
              <td>
                <Cell
                  column={column}
                  draft={drafts[column.name]}
                  onChange={(value, before) => change(column.name, value, before)}
                  settles={settles}
                  error={error}
                />
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function Cell({
  column: { name, text, hidden, masked, problems, input },
  draft,
  onChange,
  settles,
  error,
}: {
  column: ImportRowColumn;
  draft: string | undefined;
  onChange: (value: string, before: string) => void;
  settles: boolean;
  error: unknown;
}) {
  const texts = t.imports.refusals;
  const id = useId();
  const refused = error ? problemIn(error, name) : null;
  const notes = problems.length > 0 || refused;
  const told = {
    "aria-label": name,
    "aria-invalid": notes ? (true as const) : undefined,
    "aria-describedby": notes ? id : undefined,
  };
  const form = input?.form && t.imports.forms[input.form];
  return (
    <>
      {hidden ? (
        <span className="muted">{texts.hidden}</span>
      ) : !settles || !input ? (
        <span>{text || <span className="muted">{texts.empty}</span>}</span>
      ) : isChosen(input) ? (
        <Choice {...told} input={input} text={text} draft={draft} onChange={onChange} />
      ) : (
        <input
          {...told}
          value={draft ?? text}
          title={form ?? undefined}
          onChange={({ target }) => onChange(target.value, text)}
        />
      )}
      {masked && settles && input && <span className="help">{texts.partly}</span>}
      {notes && (
        <ul id={id} className="error">
          {problems.map((problem) => (
            <Problem key={problem.text} problem={problem} />
          ))}
          {problems.length > 0 && settles && form && <li>{texts.writtenAs(form)}</li>}
          {refused && <li>{refused}</li>}
        </ul>
      )}
    </>
  );
}

const isChosen = ({ type }: ImportRowInput) => type === "list" || type === "boolean";
const problemIn = (error: unknown, column: string) =>
  (error as { field?: string | null }).field === `cells.${column}` ? messageOf(error) : null;

const choicesOf = ({ type, choices }: ImportRowInput) =>
  type === "boolean"
    ? [
        { value: "true", label: t.common.yes },
        { value: "false", label: t.common.no },
      ]
    : choices.map(({ key, labels }) => ({ value: key, label: named(labels) }));

/** What the file has is one of the values, or is offered as it is. */
function Choice({
  input,
  text,
  draft,
  onChange,
  ...told
}: {
  input: ImportRowInput;
  text: string;
  draft: string | undefined;
  onChange: (value: string, before: string) => void;
  "aria-label": string;
  "aria-invalid": true | undefined;
  "aria-describedby": string | undefined;
}) {
  const texts = t.imports.refusals;
  const choices = choicesOf(input);
  const known = choices.some(({ value }) => value === input.chosen);
  const before = known ? input.chosen! : text;
  return (
    <select
      {...told}
      value={draft ?? before}
      onChange={({ target }) => onChange(target.value, before)}
    >
      {!known && <option value={text}>{text ? texts.asInFile(text) : texts.empty}</option>}
      {/* It can be emptied, whatever the file has. */}
      {text && <option value="">{texts.empty}</option>}
      {choices.map(({ value, label }) => (
        <option key={value} value={value}>
          {label}
        </option>
      ))}
    </select>
  );
}

/** Says once what a word means, for all the rows that have it. */
function Word({
  run,
  action,
  column,
  input,
  word: { word, list, rows, others },
  onStart,
}: {
  run: ImportRunPage;
  action: Action<ImportRowAction>;
  column: string;
  input: ImportRowInput;
  word: ImportWordToLearn;
  /** All of them are tried again, this row too. */
  onStart: () => void;
}) {
  const texts = t.imports.refusals;
  const { tenant, can, path, perform } = useTenant();
  const refresh = useRefreshImports();
  const [value, setValue] = useState("");
  const learn = useAction({
    mutationFn: () => {
      const lesson: ImportLesson = { column, word, value };
      return perform<ImportRunPage>(action, "POST", `${refusalsOf(run)}/words`, lesson);
    },
    onSuccess: () => {
      onStart();
      return refresh();
    },
  });
  return (
    <div className="import-word stack tight">
      <Select
        label={texts.means(word)}
        help={texts.meansFor(rows, others)}
        value={value}
        onChange={setValue}
        options={[{ value: "", label: texts.choose }, ...choicesOf(input)]}
      />
      <ErrorNote error={learn.error} />
      <div>
        <Button
          writes
          idle={!value || Boolean(action.off)}
          busy={learn.isPending}
          onClick={() => learn.mutate()}
        >
          {ownName(action.names)}
        </Button>
      </div>
      {list && (
        <p className="muted">
          {can("schemas.write") ? (
            <Link className="link" to={path(pathTo(run.object, { kind: "table", table: list }))}>
              {texts.addToList(word)}
            </Link>
          ) : (
            t.common.askAccess(texts.toAddToList(word), tenant.name)
          )}{" "}
          {texts.thenRetry}
        </p>
      )}
    </div>
  );
}

function Abandon({
  number,
  address,
  action,
  onClose,
  onDone,
}: {
  number: number;
  address: string;
  action: Action<ImportRowAction>;
  onClose: () => void;
  onDone: () => void;
}) {
  const texts = t.imports.refusals;
  const { perform } = useTenant();
  const refresh = useRefreshImports();
  const abandon = useAction({
    mutationFn: () => perform<void>(action, "POST", `${address}/abandon`),
    onSuccess: () => {
      onDone();
      return refresh();
    },
  });
  return (
    <Dialog title={texts.abandoning(number)} onClose={onClose}>
      <p>{texts.abandonHelp}</p>
      <ErrorNote error={abandon.error} />
      <div className="row end">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button danger primary writes busy={abandon.isPending} onClick={() => abandon.mutate()}>
          {ownName(action.names)}
        </Button>
      </div>
    </Dialog>
  );
}
