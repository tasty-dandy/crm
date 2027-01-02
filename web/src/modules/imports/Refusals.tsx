import { useEffect, useRef, useState } from "react";
import { useLocation, useSearchParams } from "react-router";
import type { Action } from "../../api/types/Action.ts";
import type { ImportRefusalGroup } from "../../api/types/ImportRefusalGroup.ts";
import type { ImportRefusedRow } from "../../api/types/ImportRefusedRow.ts";
import type { ImportRunAction } from "../../api/types/ImportRunAction.ts";
import type { ImportRunPage } from "../../api/types/ImportRunPage.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { textOf } from "../../i18n/messages.ts";
import { ownName } from "../../i18n/names.ts";
import { number as written, type Reason } from "../../i18n/words.ts";
import {
  Button,
  Checkbox,
  Dialog,
  ErrorNote,
  LoadFailure,
  Loading,
} from "../../ui/controls.tsx";
import { saveFile } from "../../ui/files.ts";
import { calendarDate, moment } from "../../ui/format.ts";
import { SearchBox } from "../records/SearchBox.tsx";
import { REFUSALS } from "./address.ts";
import { PAGE, refusalsOf, useRefreshImports, useRefusalGroups, useRefusals } from "./queries.ts";
import { type Drafts, RefusedRow } from "./RefusedRow.tsx";

/** In the address of the page: what is looked at can be sent to someone. */
const [GROUP, SEARCH, ABANDONED, ROW, PAGE_OF] = ["raison", "recherche", "abandonnees", "ligne", "page"];

/** What stays while the rows are tried again, and when the last one is settled. */
export interface Kept {
  /** What is typed in each row. */
  drafts: Record<number, Drafts>;
  /** What became of the last one. */
  told: string | null;
}

export const NOTHING_KEPT: Kept = { drafts: {}, told: null };

/** The rows that a file refused: what is wrong with them, and what to do about it. */
export function Refusals({
  run,
  kept: { drafts },
  onKeep,
}: {
  run: ImportRunPage;
  kept: Kept;
  onKeep: (change: (kept: Kept) => Kept) => void;
}) {
  const texts = t.imports.refusals;
  const [params, setParams] = useSearchParams();
  const groups = useRefusalGroups(run);
  const title = useArrival();

  const row = Number(params.get(ROW)) || null;
  // Once the last one is settled, only those that were given up are left.
  const abandoned = run.refused === 0 || params.has(ABANDONED);
  const group = abandoned ? undefined : groups.data?.find(({ key }) => key === params.get(GROUP));
  const looked = {
    group: group?.key ?? null,
    search: params.get(SEARCH) ?? "",
    abandoned,
    page: Math.max(0, Math.trunc(Number(params.get(PAGE_OF))) || 0),
  };
  const refusals = useRefusals(run, looked);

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
  const keep = (number: number, typed: Drafts, told: string | null) =>
    onKeep((kept) => {
      const { [number]: _, ...others } = kept.drafts;
      return {
        drafts: Object.keys(typed).length > 0 ? { ...others, [number]: typed } : others,
        told,
      };
    });
  /** `said`: what became of the row. Without it, it is still there. */
  function settled(number: number, said?: string) {
    keep(number, {}, said ?? null);
    if (said) show({ [ROW]: null });
  }

  return (
    <section id={REFUSALS} className="card stack tight">
      <h2 ref={title} tabIndex={-1}>
        {run.refused > 0 ? texts.title(run.refused) : texts.titleAbandoned(run.abandoned)}
      </h2>
      {run.newer && run.refused > 0 && (
        <p className="banner warm">{texts.newer(moment(run.newer))}</p>
      )}
      <Filters
        run={run}
        groups={groups.data ?? []}
        group={group}
        abandoned={abandoned}
        search={looked.search}
        onChange={look}
      />
      <div className={row ? "import-explorer open" : "import-explorer"}>
        <div className="stack tight import-list">
          {/* Said once, however many they are. */}
          {group && <p className="import-reason">{texts.sameReason(group.text, group.rows)}</p>}
          {refusals.data ? (
            <Rows
              rows={refusals.data.rows}
              column={group ? columnOf(refusals.data.rows, group) : undefined}
              text={group?.text}
              opened={row}
              drafts={drafts}
              onOpen={(number) => {
                onKeep((kept) => ({ ...kept, told: null }));
                show({ [ROW]: String(number) });
              }}
            />
          ) : refusals.error ? (
            <LoadFailure error={refusals.error} retry={() => void refusals.refetch()} />
          ) : (
            <Loading />
          )}
          <Pages
            page={looked.page}
            total={refusals.data?.total ?? 0}
            onChange={(page) => show({ [PAGE_OF]: page ? String(page) : null })}
          />
        </div>
        {row && (
          <RefusedRow
            key={row}
            run={run}
            number={row}
            drafts={drafts[row] ?? {}}
            onDraft={(typed) => keep(row, typed, null)}
            onSettled={(said) => settled(row, said)}
            onClose={() => show({ [ROW]: null })}
          />
        )}
      </div>
      {!run.trial && run.refused > 0 && <All run={run} groups={groups.data ?? []} />}
      {run.kept_until && (
        <p className="muted">{texts.keptUntil(calendarDate(run.kept_until.slice(0, 10)))}</p>
      )}
    </section>
  );
}

/** From « 5 refusées », the page opens on them. */
function useArrival() {
  const title = useRef<HTMLHeadingElement>(null);
  const { hash } = useLocation();
  useEffect(() => {
    if (hash !== `#${REFUSALS}`) return;
    title.current?.scrollIntoView();
    title.current?.focus({ preventScroll: true });
  }, [hash]);
  return title;
}

/** The column that this reason is about, when it is about one. */
function columnOf(rows: ImportRefusedRow[], { reason, text }: ImportRefusalGroup) {
  const problems = rows.flatMap((row) => row.problems);
  const found = problems.find(
    (one) => one.reason === reason && one.column && text.startsWith(one.column),
  );
  return found?.column ?? undefined;
}

function Filters({
  run,
  groups,
  group,
  abandoned,
  search,
  onChange,
}: {
  run: ImportRunPage;
  groups: ImportRefusalGroup[];
  group: ImportRefusalGroup | undefined;
  abandoned: boolean;
  search: string;
  onChange: (changes: Record<string, string | null>) => void;
}) {
  const texts = t.imports.refusals;
  const filters = [
    ...(run.refused > 0
      ? [
          { key: "all", text: texts.all, rows: run.refused, chosen: !abandoned && !group, to: {} },
          ...groups.map(({ key, text, rows }) => ({
            key, text, rows, chosen: key === group?.key, to: { [GROUP!]: key },
          })),
        ]
      : []),
    ...(run.abandoned > 0
      ? [
          {
            key: "abandoned",
            text: texts.abandoned,
            rows: run.abandoned,
            chosen: abandoned,
            to: { [ABANDONED!]: "1" },
          },
        ]
      : []),
  ];
  return (
    <div className="import-filters">
      <fieldset>
        <legend className="visually-hidden">{texts.filter}</legend>
        {filters.map(({ key, text, rows, chosen, to }) => (
          <button
            key={key}
            type="button"
            aria-pressed={chosen}
            onClick={() => onChange({ [GROUP!]: null, [ABANDONED!]: null, ...to })}
          >
            {text} <strong>{written(rows)}</strong>
          </button>
        ))}
      </fieldset>
      <SearchBox
        label={texts.search}
        value={search}
        onChange={(search) => onChange({ [SEARCH!]: search || null })}
      />
    </div>
  );
}

function Rows({
  rows,
  column,
  text,
  opened,
  drafts,
  onOpen,
}: {
  rows: ImportRefusedRow[];
  /** All of them are wrong there: what each one has is enough. */
  column: string | undefined;
  /** What is already said for all of them. */
  text: string | undefined;
  opened: number | null;
  drafts: Record<number, Drafts>;
  onOpen: (number: number) => void;
}) {
  const texts = t.imports;
  if (rows.length === 0) return <p className="muted">{texts.refusals.noneFound}</p>;
  const said = ({ cells, problems }: ImportRefusedRow) => {
    if (column) return [cellText(cells[column])];
    return problems.map((problem) => problem.text).filter((one) => one !== text);
  };
  return (
    <div className="table-card import-refusals">
      <table aria-label={texts.refusedRows}>
        <thead>
          <tr>
            <th scope="col">{texts.row}</th>
            <th scope="col">{column ?? texts.wrong}</th>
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
              <td>
                <ul>
                  {said(row).map((one) => (
                    <li key={one}>{one}</li>
                  ))}
                  {drafts[row.number] && <li className="muted">{texts.refusals.toImport}</li>}
                </ul>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

const cellText = (cell: unknown) =>
  typeof cell === "string"
    ? cell
    : typeof cell === "number"
      ? written(cell)
      : typeof cell === "boolean"
        ? cell
          ? t.common.yes
          : t.common.no
        : t.imports.refusals.empty;

function Pages({
  page,
  total,
  onChange,
}: {
  page: number;
  total: number;
  onChange: (page: number) => void;
}) {
  const texts = t.imports;
  const first = page * PAGE;
  // After some were settled, the last page can be empty.
  const beyond = total > 0 && first >= total;
  useEffect(() => {
    if (beyond) onChange(Math.ceil(total / PAGE) - 1);
  });
  if (total <= PAGE) return null;
  return (
    <div className="row">
      <Button idle={page === 0} onClick={() => onChange(page - 1)}>
        {texts.before}
      </Button>
      <span>{texts.shown(first + 1, Math.min(first + PAGE, total), total)}</span>
      <Button idle={first + PAGE >= total} onClick={() => onChange(page + 1)}>
        {texts.after}
      </Button>
    </div>
  );
}

/** The same rows, in a file to correct there. */
export function Download({ run, action }: { run: ImportRunPage; action: Action<ImportRunAction> }) {
  const { perform } = useTenant();
  const saving = useAction({
    mutationFn: () =>
      perform<Blob>(action, "GET", `${refusalsOf(run)}/file`, undefined, { file: true }),
    onSuccess: (file) =>
      saveFile(file, `${run.file.replace(/\.\w+$/, "")} - ${t.imports.refusedFile}.xlsx`),
  });
  return (
    <>
      <ErrorNote error={saving.error} />
      <Button idle={Boolean(action.off)} busy={saving.isPending} onClick={() => saving.mutate()}>
        {ownName(action.names)}
      </Button>
    </>
  );
}

/** What is done with all of them. */
function All({ run, groups }: { run: ImportRunPage; groups: ImportRefusalGroup[] }) {
  const [retrying, setRetrying] = useState(false);
  const download = run.actions.find(({ key }) => key === "download");
  const retry = run.actions.find(({ key }) => key === "retry");
  const off = retry?.off ?? download?.off;
  return (
    <>
      {off && <p className="muted">{textOf(off as Reason)}</p>}
      <div className="row">
        {download && <Download run={run} action={download} />}
        {retry && (
          <Button writes idle={Boolean(retry.off)} onClick={() => setRetrying(true)}>
            {ownName(retry.names)}
          </Button>
        )}
      </div>
      {retrying && retry && (
        <Retry run={run} action={retry} groups={groups} onClose={() => setRetrying(false)} />
      )}
    </>
  );
}

function Retry({
  run,
  action,
  groups,
  onClose,
}: {
  run: ImportRunPage;
  action: Action<ImportRunAction>;
  groups: ImportRefusalGroup[];
  onClose: () => void;
}) {
  const texts = t.imports.refusals;
  const { perform } = useTenant();
  const refresh = useRefreshImports();
  const [confirmed, setConfirmed] = useState(false);
  const changed = groups.find(({ reason }) => reason === "changed_since_file")?.rows ?? 0;
  const retry = useAction({
    mutationFn: () =>
      perform<ImportRunPage>(action, "POST", `${refusalsOf(run)}/retry`, { confirmed }),
    onSuccess: refresh,
    onDone: onClose,
  });
  return (
    <Dialog title={texts.retrying(run.refused)} onClose={onClose}>
      <p>{texts.retryHelp}</p>
      {changed > 0 ? (
        <Checkbox label={texts.changedToo(changed)} checked={confirmed} onChange={setConfirmed} />
      ) : (
        <p className="muted">{texts.changedStay}</p>
      )}
      <ErrorNote error={retry.error} />
      <div className="row end">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button primary writes busy={retry.isPending} onClick={() => retry.mutate()}>
          {ownName(action.names)}
        </Button>
      </div>
    </Dialog>
  );
}
