import { useEffect, useRef, useState } from "react";
import { useLocation, useSearchParams } from "react-router";
import type { Action } from "../../api/types/Action.ts";
import type { ImportAlikeChoice } from "../../api/types/ImportAlikeChoice.ts";
import type { ImportAlikeChosen } from "../../api/types/ImportAlikeChosen.ts";
import type { ImportAlikeChosenForAll } from "../../api/types/ImportAlikeChosenForAll.ts";
import type { ImportAlikePage } from "../../api/types/ImportAlikePage.ts";
import type { ImportAlikeRow } from "../../api/types/ImportAlikeRow.ts";
import type { ImportRunPage } from "../../api/types/ImportRunPage.ts";
import type { ImportSettled } from "../../api/types/ImportSettled.ts";
import { ApiError } from "../../api/error.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { textOf } from "../../i18n/messages.ts";
import { ownName } from "../../i18n/names.ts";
import { number as written, type Reason } from "../../i18n/words.ts";
import { Button, Dialog, ErrorNote, LoadFailure, Loading } from "../../ui/controls.tsx";
import { SearchBox } from "../records/SearchBox.tsx";
import { SimilarTable } from "../records/SimilarRecords.tsx";
import { ALIKE } from "./address.ts";
import { Pages } from "../../ui/Pages.tsx";
import { alikeOf, PAGE, useAlikeRow, useAlikeRows, useRefreshImports } from "./queries.ts";
import { CellsRead } from "./RefusedRow.tsx";

/** In the address of the page, beside those of the refused rows and of the preview. */
const [SETTLED, SEARCH, ROW, PAGE_OF] = ["tranchees", "ressemble", "semblable", "partie"] as const;

interface Props {
  run: ImportRunPage;
  /** What became of the last row: it is not in the list any more. */
  onTold: (told: string | null) => void;
}

/** The rows that look like records, or like each other: someone says what they are. */
export function Alike({ run, onTold }: Props) {
  const texts = t.imports.alike;
  const { waiting, others } = run.alike_rows;
  const [params, setParams] = useSearchParams();
  const title = useArrival();

  const row = Number(params.get(ROW)) || null;
  const settled = waiting === 0 || (others > 0 && params.has(SETTLED));
  const search = params.get(SEARCH) ?? "";
  const page = Math.max(0, Math.trunc(Number(params.get(PAGE_OF))) || 0);
  const rows = useAlikeRows(run, { waiting: !settled, search, page });

  function show(changes: Record<string, string | null>) {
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
  }
  /** Another list: it starts again, without the row that was open. */
  const look = (changes: Record<string, string | null>) =>
    show({ [PAGE_OF]: null, [ROW]: null, ...changes });
  const filters = [
    { key: "waiting", text: texts.waiting, rows: waiting, chosen: !settled, to: null },
    { key: "settled", text: texts.settled, rows: others, chosen: settled, to: "1" },
  ].filter((one) => one.rows > 0);

  return (
    <section id={ALIKE} className="card stack tight">
      <div>
        <h2 ref={title} tabIndex={-1}>
          {waiting > 0 ? texts.title(waiting) : texts.titleSettled}
        </h2>
        {waiting > 0 && <p className="muted">{texts.help}</p>}
      </div>
      <div className="import-filters">
        <fieldset>
          <legend className="visually-hidden">{texts.filter}</legend>
          {filters.map(({ key, text, rows, chosen, to }) => (
            <button
              key={key}
              type="button"
              aria-pressed={chosen}
              onClick={() => look({ [SETTLED]: to })}
            >
              {text} <strong>{written(rows)}</strong>
            </button>
          ))}
        </fieldset>
        <SearchBox
          label={t.imports.refusals.search}
          value={search}
          onChange={(text) => look({ [SEARCH]: text || null })}
        />
      </div>
      <div className={row ? "import-explorer open" : "import-explorer"}>
        <div className="stack tight import-list">
          {rows.data ? (
            <Rows
              run={run}
              rows={rows.data.rows}
              settled={settled}
              opened={row}
              onOpen={(number) => {
                onTold(null);
                show({ [ROW]: String(number) });
              }}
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
        {row && (
          <AlikeRow
            key={row}
            run={run}
            number={row}
            onSettled={(said) => {
              onTold(said);
              show({ [ROW]: null });
              title.current?.focus({ preventScroll: true });
            }}
            onClose={() => show({ [ROW]: null })}
          />
        )}
      </div>
      {waiting > 0 && <All run={run} />}
    </section>
  );
}

/** From what is said before the import, the page opens on them. */
function useArrival() {
  const title = useRef<HTMLHeadingElement>(null);
  const { hash, key } = useLocation();
  useEffect(() => {
    if (hash !== `#${ALIKE}`) return;
    title.current?.scrollIntoView();
    title.current?.focus({ preventScroll: true });
  }, [hash, key]);
  return title;
}

/** What someone said of a row, or what was done without asking. */
function saidOf(run: ImportRunPage, { choice, record }: ImportAlikeRow): string {
  const texts = t.imports.alike;
  if (!choice) return texts.says.none;
  const said = run.trial ? texts.says : texts.did;
  return choice === "update" ? said.update(record?.name ?? null) : said[choice];
}

function Rows({
  run,
  rows,
  settled,
  opened,
  onOpen,
}: {
  run: ImportRunPage;
  rows: ImportAlikeRow[];
  settled: boolean;
  opened: number | null;
  onOpen: (number: number) => void;
}) {
  const texts = t.imports;
  if (rows.length === 0) return <p className="muted">{texts.refusals.noneFound}</p>;
  return (
    <div className="table-card import-refusals">
      <table aria-label={texts.alike.list}>
        <thead>
          <tr>
            <th scope="col">{texts.row}</th>
            <th scope="col">{texts.preview.record}</th>
            <th scope="col">{settled ? texts.alike.choice : texts.alike.looksLike}</th>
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
              <td>{row.name}</td>
              <td data-label={settled ? texts.alike.choice : texts.alike.looksLike}>
                {settled ? (
                  <div className="chips">
                    <span>{saidOf(run, row)}</span>
                    {row.changed_since && (
                      <span className="chip to-change">{texts.preview.changedSince}</span>
                    )}
                  </div>
                ) : (
                  <ul>
                    {row.records.map(({ id, name, archived }) => (
                      <li key={id}>
                        {name}{" "}
                        {archived && (
                          <span className="chip inactive">{t.duplicates.alike.archived}</span>
                        )}
                      </li>
                    ))}
                    {row.row !== null && <li>{texts.alike.sameAs(row.row)}</li>}
                  </ul>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

interface RowProps {
  run: ImportRunPage;
  number: number;
  onSettled: (said: string) => void;
  onClose: () => void;
}

/** One of them beside the records that it looks like. */
function AlikeRow(props: RowProps) {
  const { run, number, onClose } = props;
  const texts = t.imports;
  const row = useAlikeRow(run, number);
  const title = useRef<HTMLHeadingElement>(null);
  // On a phone, it takes the place of the list.
  useEffect(() => title.current?.focus(), []);
  return (
    <section className="import-opened stack tight" aria-labelledby="import-alike">
      <div className="row apart">
        <h3 id="import-alike" ref={title} tabIndex={-1}>
          {row.data?.name ? texts.preview.opened(row.data.name, number) : texts.refusals.row(number)}
        </h3>
        <Button onClick={onClose}>{texts.refusals.backToRows}</Button>
      </div>
      {row.data ? (
        <Opened {...props} row={row.data} />
      ) : row.error ? (
        row.error instanceof ApiError && row.error.status === 404 ? (
          <p>{texts.alike.gone}</p>
        ) : (
          <LoadFailure error={row.error} retry={() => void row.refetch()} />
        )
      ) : (
        <Loading />
      )}
    </section>
  );
}

function Opened({ run, row, onSettled }: RowProps & { row: ImportAlikePage }) {
  const texts = t.imports.alike;
  const { perform } = useTenant();
  const refresh = useRefreshImports();
  const [leaving, setLeaving] = useState(false);
  const actionOf = (key: ImportAlikeChoice) => row.actions.find((one) => one.key === key);
  const [create, update, skip] = [actionOf("create"), actionOf("update"), actionOf("skip")];
  const choosing = useAction({
    mutationFn: ({ choice, record }: ImportAlikeChosen) => {
      const chosen: ImportAlikeChosen = { choice, record };
      const [action, address] = [actionOf(choice)!, `${alikeOf(run)}/rows/${row.number}`];
      return perform<ImportSettled>(action, "PUT", address, chosen);
    },
    onSuccess: async (_, { choice, record }) => {
      const named = row.records.find(({ id }) => id === record) ?? null;
      const said = saidOf(run, { ...row, choice, record: named });
      onSettled(texts.chosen(row.number, said));
      await refresh();
    },
    onDone: () => setLeaving(false),
  });
  const choose = (choice: ImportAlikeChoice, record: string | null = null) =>
    choosing.mutate({ choice, record });
  const isBusy = (choice: ImportAlikeChoice, record: string | null = null) =>
    choosing.isPending &&
    choosing.variables?.choice === choice &&
    choosing.variables.record === record;
  const off = [create, update, skip].find((one) => one?.off)?.off;
  const archived = row.records.some((one) => one.archived);
  return (
    <>
      {!row.waiting && (
        <p>
          <span className="chip primary">{saidOf(run, row)}</span>
        </p>
      )}
      {row.changed_since && <p className="banner warm">{texts.changedSince}</p>}
      {row.similar && (
        <>
          <h4>{texts.records}</h4>
          <SimilarTable
            similar={row.similar}
            title={texts.records}
            choose={
              update && {
                title: texts.choice,
                of: ({ id, name, archived: isArchived }) =>
                  !isArchived && (
                    <Button
                      writes
                      idle={Boolean(update.off)}
                      busy={isBusy("update", id)}
                      aria-label={texts.updateOne(ownName(update.names), name)}
                      onClick={() => choose("update", id)}
                    >
                      {ownName(update.names)}
                    </Button>
                  ),
              }
            }
          />
          {archived && <p className="muted">{texts.archivedHelp}</p>}
        </>
      )}
      {row.row !== null && (
        <p>{row.records.length > 0 ? texts.andRow(row.row) : texts.onlyRow(row.row)}</p>
      )}
      {row.columns.length > 0 && <CellsRead columns={row.columns} />}
      {off && <p className="muted">{textOf(off as Reason)}</p>}
      <ErrorNote error={choosing.error} />
      <div className="row end">
        {skip && (
          <Button
            writes
            idle={Boolean(skip.off)}
            busy={isBusy("skip")}
            // In a trial, they can still change their mind.
            onClick={() => (run.trial ? choose("skip") : setLeaving(true))}
          >
            {ownName(skip.names)}
          </Button>
        )}
        {create && (
          <Button
            primary
            writes
            idle={Boolean(create.off)}
            busy={isBusy("create")}
            onClick={() => choose("create")}
          >
            {ownName(create.names)}
          </Button>
        )}
      </div>
      {leaving && skip && (
        <Dialog title={ownName(skip.names)} onClose={() => setLeaving(false)}>
          <p>{texts.skipHelp}</p>
          <ErrorNote error={choosing.error} />
          <div className="row end">
            <Button onClick={() => setLeaving(false)}>{t.common.cancel}</Button>
            <Button danger primary writes busy={choosing.isPending} onClick={() => choose("skip")}>
              {ownName(skip.names)}
            </Button>
          </div>
        </Dialog>
      )}
    </>
  );
}

/** The same said of all those that wait. */
function All({ run }: { run: ImportRunPage }) {
  const texts = t.imports.alike;
  const [asked, setAsked] = useState<Action<ImportAlikeChoice> | null>(null);
  const { waiting, actions } = run.alike_rows;
  const off = actions.find((one) => one.off)?.off;
  return (
    <fieldset className="import-all">
      <legend>{texts.forAll(waiting)}</legend>
      {off && <p className="muted">{textOf(off as Reason)}</p>}
      <div className="row">
        {actions.map((action) => (
          <Button
            key={action.key}
            writes
            idle={Boolean(action.off)}
            onClick={() => setAsked(action)}
          >
            {ownName(action.names)}
          </Button>
        ))}
      </div>
      {asked && <ForAll run={run} action={asked} onClose={() => setAsked(null)} />}
    </fieldset>
  );
}

function ForAll({
  run,
  action,
  onClose,
}: {
  run: ImportRunPage;
  action: Action<ImportAlikeChoice>;
  onClose: () => void;
}) {
  const texts = t.imports.alike;
  const { perform } = useTenant();
  const refresh = useRefreshImports();
  const choosing = useAction({
    mutationFn: () => {
      const chosen: ImportAlikeChosenForAll = { choice: action.key };
      return perform<ImportRunPage>(action, "POST", alikeOf(run), chosen);
    },
    onSuccess: refresh,
    onDone: onClose,
  });
  return (
    <Dialog title={ownName(action.names)} onClose={onClose}>
      <p>{texts.sure(run.alike_rows.waiting)}</p>
      {action.key === "update" && <p>{texts.updateHelp}</p>}
      {!run.trial && <p>{action.key === "skip" ? texts.skipHelp : texts.afterHelp}</p>}
      <ErrorNote error={choosing.error} />
      <div className="row end">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button primary writes busy={choosing.isPending} onClick={() => choosing.mutate()}>
          {ownName(action.names)}
        </Button>
      </div>
    </Dialog>
  );
}
