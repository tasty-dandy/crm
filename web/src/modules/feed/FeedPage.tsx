/** What a program such as Excel or Power BI reads here: an administrator chooses it. */
import { Fragment, type ReactNode, useRef, useState } from "react";
import type { DataExposure } from "../../api/types/DataExposure.ts";
import type { ExposedColumn } from "../../api/types/ExposedColumn.ts";
import type { ExposedObject } from "../../api/types/ExposedObject.ts";
import type { ReportReader } from "../../api/types/ReportReader.ts";
import { useAction } from "../../api/useAction.ts";
import { COMPANY_CONNECTIONS_PAGE, NEW_KEY_PAGE, opensApiAccess } from "../../core/apiAccess.ts";
import { useRefresh } from "../../core/queries.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { textOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import type { Reason } from "../../i18n/words.ts";
import { CopyField } from "../../ui/CopyField.tsx";
import {
  BackLink,
  Button,
  Checkbox,
  Dialog,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  Opener,
  SaveButton,
  usePageTitle,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { calendarDate, list, moment } from "../../ui/format.ts";
import { Icon } from "../../ui/Icon.tsx";
import {
  byModule,
  comesOut,
  type Draft,
  draftOf,
  endingOf,
  FEED_ADDRESS,
  inputOf,
  isSame,
  lost,
  personalOut,
  type Told,
  VIEWS_PAGE,
  waiting,
  withColumn,
  withObject,
} from "./exposure.ts";
import { EXPOSURE, useExposure, useViews } from "./queries.ts";
import { Snowflake } from "./Snowflake.tsx";
import "./feed.css";

/** Names these people only as those in charge of the records. */
const PEOPLE = "user";

export function FeedPage() {
  const texts = t.feed;
  usePageTitle(texts.title);
  const { tenant, path } = useTenant();
  const exposure = useExposure();
  // The frame of the settings says whom they are for.
  if (!tenant.is_admin) return null;
  return (
    <>
      <BackLink to={path("reglages")}>{t.core.settings}</BackLink>
      <div className="lines">
        <h2>{texts.title}</h2>
        <span className="muted">{texts.subtitle(tenant.name)}</span>
      </div>
      <p className="banner warm">{texts.seenByAll}</p>
      {exposure.data ? (
        <>
          <Objects key={JSON.stringify(exposure.data.objects)} {...exposure.data} />
          <Views />
          <Readers readers={exposure.data.readers} />
          <Snowflake />
        </>
      ) : exposure.error ? (
        <LoadFailure error={exposure.error} retry={() => void exposure.refetch()} />
      ) : (
        <Loading />
      )}
    </>
  );
}

const toldOf = (all: Told[]) =>
  all.map(({ object, columns }) =>
    texted(named(object.labels), list(columns.map(({ labels }) => named(labels)))),
  );

const texted = (name: string, value: string) => name + t.common.colon + value;

function Objects({ objects, change }: DataExposure) {
  const texts = t.feed;
  const { perform } = useTenant();
  const refresh = useRefresh();
  const views = useViews();
  const before = draftOf(objects);
  const [draft, setDraft] = useState<Draft>(before);
  const [asked, setAsked] = useState<"losing" | "cancelling" | null>(null);
  const toSave = useRef<HTMLFormElement>(null);
  const changed = !isSame(objects, draft, before);
  const missing = lost(objects, before, draft);
  const loses = missing.objects.length + missing.columns.length > 0;
  const unsaved = useUnsavedChanges(changed, toSave);
  const save = useAction({
    mutationFn: () => perform<void>(change, "PUT", EXPOSURE, inputOf(objects, draft)),
    onSuccess: () => {
      setAsked(null);
      unsaved.release();
      return refresh();
    },
  });
  const off = change.off as Reason | null;
  const edit = (next: Draft) => {
    save.reset();
    setDraft(next);
  };
  const personal = personalOut(objects, before, draft);
  const fresh = waiting(objects);
  return (
    <form
      ref={toSave}
      className="card stack"
      aria-labelledby="exposed"
      onSubmit={(event) => {
        event.preventDefault();
        if (!changed || save.isPending) return;
        if (loses) setAsked("losing");
        else save.mutate();
      }}
    >
      <div className="row apart">
        <h2 id="exposed">{texts.exposed}</h2>
        <span className="chip">{texts.count(draft.objects.length, objects.length)}</span>
      </div>
      {/* A view comes out by itself. */}
      {before.objects.length === 0 && views.data?.views.length === 0 && (
        <div className="banner info">
          <div>
            <strong>{texts.none}</strong> {texts.noneHelp}
          </div>
        </div>
      )}
      {off && <p className="banner plain">{textOf(off)}</p>}
      {byModule(objects).map(({ module, objects }) => (
        <fieldset key={JSON.stringify(module)} className="feed-module">
          <legend>{module ? texts.module(named(module)) : texts.base}</legend>
          {objects.map((object) => (
            <One
              key={object.object}
              object={object}
              draft={draft}
              disabled={off !== null || save.isPending}
              onChange={edit}
            />
          ))}
        </fieldset>
      ))}
      {fresh.length > 0 && (
        <Note kind="info" title={texts.fresh} lines={toldOf(fresh)}>
          {texts.freshHelp}
        </Note>
      )}
      {personal.already.length > 0 && (
        <Note
          kind="plain"
          title={texts.personalOut(countOf(personal.already))}
          lines={toldOf(personal.already)}
        />
      )}
      {personal.coming.length > 0 && (
        <Note
          kind="warm"
          title={texts.personalComing(countOf(personal.coming))}
          lines={toldOf(personal.coming)}
        >
          {texts.kept}
        </Note>
      )}
      <ErrorNote error={save.error} />
      <div className="row">
        <SaveButton changed={changed} busy={save.isPending} locked={off !== null} />
        {changed && (
          <Button onClick={() => setAsked("cancelling")}>{t.common.cancel}</Button>
        )}
      </div>
      {asked === "losing" && (
        <Dialog title={texts.losing} onClose={() => setAsked(null)}>
          <ul className="bullets">
            {missing.objects.map((one) => (
              <li key={one.object}>{named(one.labels)}</li>
            ))}
            {toldOf(missing.columns).map((line) => (
              <li key={line}>{line}</li>
            ))}
          </ul>
          <p>{texts.losingHelp}</p>
          <ErrorNote error={save.error} />
          <div className="row">
            <Button onClick={() => setAsked(null)}>{t.common.cancel}</Button>
            <Button danger primary writes busy={save.isPending} onClick={() => save.mutate()}>
              {texts.lose}
            </Button>
          </div>
        </Dialog>
      )}
      {asked === "cancelling" && (
        <Dialog title={texts.cancelling} onClose={() => setAsked(null)}>
          <p>{t.common.leavingLoses}</p>
          <div className="row">
            <Button primary onClick={() => setAsked(null)}>
              {t.common.keepTyping}
            </Button>
            <Button
              onClick={() => {
                edit(before);
                setAsked(null);
              }}
            >
              {texts.forget}
            </Button>
          </div>
        </Dialog>
      )}
      {unsaved.dialog}
    </form>
  );
}

const countOf = (all: Told[]) => all.reduce((count, { columns }) => count + columns.length, 0);

function Note({
  kind,
  title,
  lines,
  children,
}: {
  kind: "warm" | "plain" | "info";
  title: string;
  lines: string[];
  children?: ReactNode;
}) {
  return (
    <output className={`banner ${kind}`}>
      <div>
        <strong>{title}</strong>
        <ul>
          {lines.map((line) => (
            <li key={line}>{line}</li>
          ))}
        </ul>
        {children}
      </div>
    </output>
  );
}

function One({
  object,
  draft,
  disabled,
  onChange,
}: {
  object: ExposedObject;
  draft: Draft;
  disabled: boolean;
  onChange: (draft: Draft) => void;
}) {
  const texts = t.feed;
  const [open, setOpen] = useState(false);
  const name = named(object.labels);
  const exposed = draft.objects.includes(object.object);
  const out = object.columns.filter((column) => comesOut(draft, object.object, column));
  const id = `columns-${object.object}`;
  const goes = [
    object.object === PEOPLE && texts.people,
    object.with.length > 0 && texts.with(list(object.with.map(named))),
    object.lists.length > 0 && texts.lists(list(object.lists.map(named))),
  ].filter(Boolean);
  return (
    <div className="feed-object">
      <div className="row apart">
        <Checkbox
          label={<strong>{name}</strong>}
          checked={exposed}
          disabled={disabled}
          help={goes.join(" ") || undefined}
          onChange={(on) => onChange(withObject(draft, object.object, on))}
        />
        <span className="row">
          {exposed && (
            <span className="muted">{texts.columns(out.length, object.columns.length)}</span>
          )}
          <Button
            className="feed-open"
            aria-expanded={open}
            aria-controls={id}
            aria-label={texts.columnsOf(name)}
            onClick={() => setOpen(!open)}
          >
            {texts.choose} <Icon name="right" size={16} />
          </Button>
        </span>
      </div>
      {open && (
        <div id={id} className="feed-columns">
          {tablesOf(object).map(({ table, columns }) => (
            <Fragment key={table}>
              {table && <h3>{table}</h3>}
              {columns.map((column, at) => (
                <Checkbox
                  key={column.key ?? at}
                  label={<ColumnName column={column} />}
                  checked={comesOut(draft, object.object, column)}
                  disabled={disabled || !exposed || column.key === null}
                  onChange={(on) => onChange(withColumn(draft, object.object, column.key!, on))}
                />
              ))}
            </Fragment>
          ))}
        </div>
      )}
    </div>
  );
}

/** The columns of the records, then those of each table that goes with them. */
function tablesOf({ columns }: ExposedObject) {
  const tables: { table: string; columns: ExposedColumn[] }[] = [];
  for (const column of columns) {
    const table = column.table ? named(column.table) : "";
    const known = tables.find((one) => one.table === table);
    if (known) known.columns.push(column);
    else tables.push({ table, columns: [column] });
  }
  return tables;
}

function ColumnName({ column }: { column: ExposedColumn }) {
  const texts = t.feed;
  return (
    <span>
      {named(column.labels)}{" "}
      {column.personal && <span className="chip to-change">{texts.personal}</span>}{" "}
      {column.is_new && <span className="chip">{texts.isNew}</span>}{" "}
      {column.key === null && <span className="muted">{texts.always}</span>}
      {column.several && <span className="muted">{texts.several}</span>}
    </span>
  );
}

/** What an administrator prepared, besides whole objects. */
function Views() {
  const texts = t.feed.prepared;
  const { path } = useTenant();
  const views = useViews();
  const off = views.data?.add.off as Reason | null | undefined;
  return (
    <section className="card stack" aria-labelledby="views">
      <div className="row apart">
        <h2 id="views">{texts.views}</h2>
        {views.data && !off && (
          <LinkButton to={path(`${VIEWS_PAGE}/nouvelle`)}>
            <Icon name="plus" /> {texts.newView}
          </LinkButton>
        )}
      </div>
      <p className="muted">{texts.viewsHelp}</p>
      {views.error && !views.data ? (
        <LoadFailure error={views.error} retry={() => void views.refetch()} />
      ) : !views.data ? (
        <Loading />
      ) : views.data.views.length === 0 ? (
        <p className="muted">{texts.noView}</p>
      ) : (
        <ul className="stack tight">
          {views.data.views.map((one) => (
            <li key={one.id} className="card row apart opens">
              <span className="lines grow">
                <strong>
                  <Opener to={path(`${VIEWS_PAGE}/${one.id}`)}>{named(one.labels)}</Opener>
                </strong>
                <span className="muted">
                  {texts.viewOf(
                    named(one.object_labels),
                    one.columns.length + 1,
                    one.guard && (one.guard_labels ? named(one.guard_labels) : one.guard),
                  )}
                </span>
              </span>
              {one.broken && <span className="chip to-change">{texts.broken}</span>}
              <Icon name="right" />
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

function Readers({ readers }: { readers: ReportReader[] }) {
  const texts = t.feed;
  const { can, path } = useTenant();
  return (
    <section className="card stack" aria-labelledby="readers">
      <div className="row apart">
        <h2 id="readers">{texts.readers}</h2>
        {opensApiAccess(can) && (
          <LinkButton writes to={path(NEW_KEY_PAGE)}>
            <Icon name="plus" /> {texts.createKey}
          </LinkButton>
        )}
      </div>
      <p className="muted">{texts.readersHelp(t.permissions["feed.read"])}</p>
      <CopyField label={texts.address} value={window.location.origin + FEED_ADDRESS} />
      <details>
        <summary>{texts.howTo}</summary>
        <ol>
          {texts.steps.map((step) => (
            <li key={step}>{step}</li>
          ))}
        </ol>
      </details>
      {readers.length === 0 ? (
        <p className="muted">{texts.noReader}</p>
      ) : (
        <ul className="stack tight">
          {readers.map((reader) => (
            <Reading key={reader.id} {...reader} />
          ))}
        </ul>
      )}
    </section>
  );
}

function Reading(reader: ReportReader) {
  const texts = t.feed;
  const { path } = useTenant();
  const { id, name, owner, last_used_at, last_day, days_left } = reader;
  const ending = endingOf(reader);
  const told = {
    too_long: texts.tooLong,
    suspended: t.access.states.suspended,
    soon: texts.endsIn(days_left ?? 0),
    fine: last_day ? texts.until(calendarDate(last_day)) : "",
  }[ending];
  return (
    <li className="card row apart opens">
      <span className="lines grow">
        <strong>
          <Opener to={path(`${COMPANY_CONNECTIONS_PAGE}/${id}`)}>{name}</Opener>
        </strong>
        <span className="muted">
          {texts.keyOf(owner)} · {last_used_at ? texts.readAt(moment(last_used_at)) : texts.neverRead}
        </span>
      </span>
      <span className={`chip ${ending === "fine" ? "customer" : "to-change"}`}>{told}</span>
      <Icon name="right" />
    </li>
  );
}
