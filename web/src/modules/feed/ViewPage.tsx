/** A view prepared for the reports: some records of an object, and some columns. */
import { useContext, useEffect, useRef, useState } from "react";
import { Link, Navigate, useLocation, useNavigate, useParams } from "react-router";
import type { Action } from "../../api/types/Action.ts";
import type { FeedAction } from "../../api/types/FeedAction.ts";
import type { Labels } from "../../api/types/Labels.ts";
import type { ReportView } from "../../api/types/ReportView.ts";
import type { ReportViewDetail } from "../../api/types/ReportViewDetail.ts";
import type { ReportViewObject } from "../../api/types/ReportViewObject.ts";
import type { ReportViews } from "../../api/types/ReportViews.ts";
import { useAction } from "../../api/useAction.ts";
import { Modules } from "../../core/module.ts";
import { NameInputs, isAboutNames } from "../../core/NameInputs.tsx";
import { useRefresh } from "../../core/queries.ts";
import { forget, keep, kept, RESUMED } from "../../core/stash.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { problemOf, textOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import { number, type Reason } from "../../i18n/words.ts";
import {
  BackLink,
  Button,
  Checkbox,
  Dialog,
  ErrorNote,
  Labeled,
  LoadFailure,
  Loading,
  SaveButton,
  SavingButton,
  Select,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { GuardChoice } from "../guards/GuardChoice.tsx";
import { useGuards } from "../guards/queries.ts";
import type { Returned } from "../guards/roundTrip.ts";
import { keyFor } from "../schemas/keys.ts";
import { FEED_PAGE, VIEWS_PAGE } from "./exposure.ts";
import { usePreview, useViews, VIEWS } from "./queries.ts";
import "./feed.css";

interface Draft {
  labels: Labels;
  /** None as long as it follows the name in English. */
  key: string | null;
  object: string;
  guard: string | null;
  columns: string[];
}

const NEW = "nouvelle";

export function ViewPage() {
  const { id = NEW } = useParams();
  const { tenant, path } = useTenant();
  const views = useViews(tenant.is_admin);
  // The frame of the settings says whom they are for.
  if (!tenant.is_admin) return null;
  const back = <BackLink to={path(FEED_PAGE)}>{t.feed.title}</BackLink>;
  if (!views.data) {
    return (
      <>
        {back}
        {views.error ? (
          <LoadFailure error={views.error} retry={() => void views.refetch()} />
        ) : (
          <Loading />
        )}
      </>
    );
  }
  const view = views.data.views.find((one) => one.id === id);
  // Deleted elsewhere.
  if (!view && id !== NEW) return <Navigate to={path(FEED_PAGE)} replace />;
  return (
    <>
      {back}
      <Form key={id} view={view ?? null} views={views.data} />
    </>
  );
}

/** What is proposed: what tells who someone is waits for a choice. */
const proposed = (object: ReportViewObject | undefined) =>
  (object?.columns ?? [])
    .filter(({ personal, linked }) => !personal && !linked)
    .map(({ key }) => key);

/** What was typed here before someone went to a guard, with the one that they made. */
function useResumed(here: string): Draft | null {
  const { tenant } = useTenant();
  const { pathname, search, state } = useLocation();
  const navigate = useNavigate();
  const back = new URLSearchParams(search).has(RESUMED);
  const [draft] = useState(() => {
    const left = back ? kept<Draft>(tenant.id, here) : null;
    const made = (state as Returned | null)?.guard;
    return left && { ...left, guard: made ?? left.guard };
  });
  useEffect(() => {
    if (!back) return;
    // Given once: it does not come back with the page, after it is saved.
    forget(tenant.id, here);
    void navigate(pathname, { replace: true });
    // oxlint-disable-next-line react/exhaustive-deps
  }, []);
  return draft;
}

function Form({ view, views }: { view: ReportViewDetail | null; views: ReportViews }) {
  const texts = t.feed.prepared;
  const { tenant, path, perform } = useTenant();
  const { objects } = views;
  const before: Draft = view
    ? {
        labels: view.labels,
        key: view.key,
        object: view.object,
        guard: view.guard,
        columns: view.columns,
      }
    : {
        labels: {},
        key: null,
        object: objects[0]?.object ?? "",
        guard: null,
        columns: proposed(objects[0]),
      };
  const here = `${VIEWS_PAGE}/${view?.id ?? NEW}`;
  const resumed = useResumed(here);
  const [draft, setDraft] = useState(resumed ?? before);
  const [asked, setAsked] = useState<"losing" | "deleting" | null>(null);
  const refresh = useRefresh();
  const guards = useGuards().data ?? [];
  const toSave = useRef<HTMLFormElement>(null);
  const changed = JSON.stringify(draft) !== JSON.stringify(before);
  const unsaved = useUnsavedChanges(changed, toSave);
  const title = view ? named(view.labels) : texts.newView;
  usePageTitle(title);
  const action: Action<FeedAction> = view ? views.update : views.add;
  const off = action.off as Reason | null;
  const locked = off !== null;
  const object = objects.find((one) => one.object === draft.object);
  const key = draft.key ?? (draft.labels.en?.trim() ? keyFor(draft.labels.en, []) : "");
  const lost = before.columns.filter((one) => !draft.columns.includes(one));
  const nameOf = (key: string) => {
    const column = object?.columns.find((one) => one.key === key);
    return column ? named(column.labels) : key;
  };
  const save = useAction({
    mutationFn: () => {
      const rest = { labels: draft.labels, guard: draft.guard, columns: draft.columns };
      return view
        ? perform<ReportView>(views.update, "PUT", `${VIEWS}/${view.id}`, rest)
        : perform<ReportView>(views.add, "POST", VIEWS, { ...rest, key, object: draft.object });
    },
    onSuccess: () => {
      setAsked(null);
      unsaved.release();
      return refresh();
    },
    onError: () => setAsked(null),
    onDone: () => unsaved.leave(path(FEED_PAGE)),
  });
  const change = (more: Partial<Draft>) => {
    save.reset();
    setDraft({ ...draft, ...more });
  };
  const problems = ["key", "object", "guard", "columns"].map((one) => problemOf(save.error, one));
  const isTold = problems.some(Boolean) || isAboutNames(save.error, tenant);
  return (
    <>
      <div className="lines">
        <h2>{title}</h2>
        <span className="muted">{texts.viewIntro}</span>
      </div>
      {off && <p className="banner plain">{textOf(off)}</p>}
      {view?.broken && <p className="banner warm">{texts.brokenHelp}</p>}
      <form
        ref={toSave}
        className="stack"
        onSubmit={(event) => {
          event.preventDefault();
          if (save.isPending) return;
          if (view && lost.length > 0) setAsked("losing");
          else save.mutate();
        }}
      >
        <section className="card stack tight">
          <h3>{texts.name}</h3>
          <p className="muted">{view ? texts.keyKept : texts.keyHelp}</p>
          <div className="feed-columns flush">
            <NameInputs
              readOnly={locked}
              value={draft.labels}
              onChange={(labels) => change({ labels })}
              error={save.error}
            />
            <TextInput
              label={texts.key}
              required
              autoComplete="off"
              spellCheck={false}
              readOnly={locked || view !== null}
              placeholder={texts.keyExample}
              value={key}
              onChange={(key) => change({ key })}
              error={problemOf(save.error, "key")}
            />
          </div>
        </section>
        <section className="card stack tight">
          <h3>{texts.records}</h3>
          <p className="muted">{texts.recordsHelp}</p>
          <Select
            label={texts.object}
            value={draft.object}
            disabled={locked || view !== null}
            onChange={(name) => {
              const next = objects.find((one) => one.object === name);
              change({ object: name, guard: null, columns: proposed(next) });
            }}
            options={objects.map((one) => ({ value: one.object, label: named(one.labels) }))}
            error={problemOf(save.error, "object")}
          />
          <Labeled label={texts.guard} error={problemOf(save.error, "guard")}>
            {(attributes) => (
              <fieldset className="guard-field" disabled={locked}>
                <GuardChoice
                  control={{ ...attributes, "aria-labelledby": "view-guard" }}
                  value={draft.guard ?? undefined}
                  guards={guards}
                  none={texts.everything}
                  trip={{ object: draft.object, back: `${here}?${RESUMED}=1`, from: title }}
                  onChange={(guard) => change({ guard })}
                  onLeave={(to) => {
                    keep(tenant.id, here, draft);
                    unsaved.release();
                    unsaved.leave(path(to));
                  }}
                />
              </fieldset>
            )}
          </Labeled>
          {object && (
            <p className="muted">{object.exposed ? texts.wholeObject : texts.hiddenObject}</p>
          )}
        </section>
        <section className="card stack tight">
          <h3>{texts.which}</h3>
          <p className="muted">{texts.whichHelp}</p>
          <div className="feed-columns flush">
            <Checkbox
              label={
                <span>
                  {texts.identifier} <span className="muted">{t.feed.always}</span>
                </span>
              }
              checked
              disabled
              onChange={() => undefined}
            />
            {object?.columns.map(({ key, labels, personal }) => (
              <Checkbox
                key={key}
                label={
                  <span>
                    {named(labels)}{" "}
                    {personal && <span className="chip to-change">{t.feed.personal}</span>}
                  </span>
                }
                checked={draft.columns.includes(key)}
                disabled={locked}
                onChange={(on) => {
                  // In the order of the object, as the server keeps them.
                  const wanted = object.columns.filter((one) =>
                    one.key === key ? on : draft.columns.includes(one.key),
                  );
                  change({ columns: wanted.map((one) => one.key) });
                }}
              />
            ))}
          </div>
          {problemOf(save.error, "columns") && (
            <p className="error">{problemOf(save.error, "columns")}</p>
          )}
        </section>
        <Preview draft={draft} nameOf={nameOf} />
        {!isTold && <ErrorNote error={save.error} />}
        <div className="row apart">
          <div className="row">
            {view ? (
              <SaveButton changed={changed} busy={save.isPending} locked={locked} />
            ) : (
              <SavingButton busy={save.isPending} locked={locked}>
                {named(views.add.names)}
              </SavingButton>
            )}
            <Button onClick={() => unsaved.leave(path(FEED_PAGE))}>{t.common.cancel}</Button>
          </div>
          {view && (
            <Button locked={views.delete.off !== null} onClick={() => setAsked("deleting")}>
              {texts.askDeletion}
            </Button>
          )}
        </div>
      </form>
      {asked === "losing" && (
        <Dialog title={texts.losingColumns} onClose={() => setAsked(null)}>
          <ul className="bullets">
            {lost.map((one) => (
              <li key={one}>{nameOf(one)}</li>
            ))}
          </ul>
          <p>{texts.losingColumnsHelp}</p>
          <div className="row">
            <Button onClick={() => setAsked(null)}>{t.common.cancel}</Button>
            <Button danger primary writes busy={save.isPending} onClick={() => save.mutate()}>
              {texts.withdraw}
            </Button>
          </div>
        </Dialog>
      )}
      {asked === "deleting" && view && (
        <Deletion
          view={view}
          action={views.delete}
          onClose={() => setAsked(null)}
          onDeleted={unsaved.release}
          onDone={() => unsaved.leave(path(FEED_PAGE), { replace: true })}
        />
      )}
      {unsaved.dialog}
    </>
  );
}

function Deletion({
  view,
  action,
  onClose,
  onDeleted,
  onDone,
}: {
  view: ReportViewDetail;
  action: Action<FeedAction>;
  onClose: () => void;
  onDeleted: () => void;
  onDone: () => void;
}) {
  const texts = t.feed.prepared;
  const { perform } = useTenant();
  const refresh = useRefresh();
  const remove = useAction({
    mutationFn: () => perform<void>(action, "DELETE", `${VIEWS}/${view.id}`),
    onSuccess: () => {
      onDeleted();
      return refresh();
    },
    onDone,
  });
  return (
    <Dialog title={texts.deleting(named(view.labels))} onClose={onClose}>
      <p>{texts.deletingHelp}</p>
      <ErrorNote error={remove.error} />
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button danger primary writes busy={remove.isPending} onClick={() => remove.mutate()}>
          {named(action.names)}
        </Button>
      </div>
    </Dialog>
  );
}

const shown = (value: string | number | boolean | null | undefined) => {
  const texts = t.feed.prepared;
  if (value === null || value === undefined || value === "") {
    return <span className="muted">{texts.empty}</span>;
  }
  if (typeof value === "boolean") return value ? texts.yes : texts.no;
  return typeof value === "number" ? number(value) : value;
};

function Preview({ draft, nameOf }: { draft: Draft; nameOf: (key: string) => string }) {
  const texts = t.feed.prepared;
  const { path } = useTenant();
  const preview = usePreview(draft);
  const list = useContext(Modules)
    .map(({ objects }) => objects?.[draft.object]?.list)
    .find(Boolean);
  const { data } = preview;
  // That of another object, as long as this one is not here.
  const columns = (data?.columns ?? []).filter((one) => one !== "id");
  return (
    <section className="card stack tight" aria-labelledby="preview">
      <h3 id="preview">{texts.preview}</h3>
      <p className="muted">{texts.previewHelp}</p>
      {draft.columns.length === 0 ? (
        <p>{texts.chooseFirst}</p>
      ) : preview.error ? (
        <ErrorNote error={preview.error} />
      ) : !data ? (
        <Loading />
      ) : (
        <>
          <output className="banner good">
            <span>
              <strong>{texts.met(data.met, data.total)}</strong>{" "}
              {list && draft.guard && (
                <Link to={path(`${list}?guard=${encodeURIComponent(draft.guard)}`)}>
                  {texts.seeThem}
                </Link>
              )}
            </span>
          </output>
          {data.rows.length === 0 ? (
            <p>{texts.noRow}</p>
          ) : (
            <div className={preview.isPlaceholderData ? "scroll stale" : "scroll"}>
              <table aria-label={texts.preview}>
                <thead>
                  <tr>
                    {columns.map((one) => (
                      <th key={one} scope="col">
                        {nameOf(one)}
                      </th>
                    ))}
                  </tr>
                </thead>
                <tbody>
                  {data.rows.map((row) => (
                    <tr key={String(row.id)}>
                      {columns.map((one) => (
                        <td key={one} data-label={nameOf(one)}>
                          {shown(row[one])}
                        </td>
                      ))}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </>
      )}
    </section>
  );
}
