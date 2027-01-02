/** How long each type of record is kept, and which ones leave soon. */
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Link, useSearchParams } from "react-router";
import type { Action } from "../../api/types/Action.ts";
import type { KeepAction } from "../../api/types/KeepAction.ts";
import type { KeptRecords } from "../../api/types/KeptRecords.ts";
import type { LeavingRecord } from "../../api/types/LeavingRecord.ts";
import type { LeavingRecords } from "../../api/types/LeavingRecords.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named, ownName } from "../../i18n/names.ts";
import {
  Button,
  ErrorNote,
  LoadFailure,
  Loading,
  usePageTitle,
} from "../../ui/controls.tsx";
import { calendarDate, dayAndYearOf } from "../../ui/format.ts";
import { CONTACTS } from "../contacts/kind.ts";
import { ContactRetention } from "../contacts/Retention.tsx";
import { useKinds } from "../own/queries.ts";
import { pathTo } from "../schemas/objects/place.ts";
import { PAGE, Pages } from "./Pages.tsx";
import { RETENTION, useRecordChange } from "./queries.ts";

export const RETENTION_PAGE = "reglages/donnees-personnelles";
const ADDRESS = "/retention";
/** In the address of the page: the type whose records are shown. */
const TYPE = "type";

export function RetentionPage() {
  usePageTitle(t.contacts.retention.title);
  const { tenant, production } = useTenant();
  // The frame of the settings says whom they are for. Nobody leaves a copy.
  if (!tenant.is_admin) return null;
  return production ? <p className="banner info">{t.contacts.retention.copy}</p> : <Loaded />;
}

function Loaded() {
  const { tenant, api } = useTenant();
  const [params] = useSearchParams();
  const shown = params.get(TYPE) ?? CONTACTS.one;
  const all = useQuery({
    queryKey: [tenant.id, RETENTION, "all"],
    queryFn: () => api<KeptRecords[]>("GET", ADDRESS),
  });
  if (all.error) return <LoadFailure error={all.error} retry={() => void all.refetch()} />;
  if (!all.data) return <Loading />;
  const asked = all.data.find(({ object }) => object === shown);
  return (
    <>
      <Types all={all.data} shown={shown} />
      {asked && asked.object !== CONTACTS.one ? (
        <Soon key={asked.object} object={asked.object} />
      ) : (
        <ContactRetention />
      )}
    </>
  );
}

function Types({ all, shown }: { all: KeptRecords[]; shown: string }) {
  const texts = t.retention;
  return (
    <section className="stack" aria-labelledby="kept">
      <div className="lines">
        <h2 id="kept">{texts.title}</h2>
        <span className="muted">{texts.intro}</span>
      </div>
      <div className="card table-card scroll">
        <table aria-labelledby="kept">
          <thead>
            <tr>
              <th scope="col">{texts.type}</th>
              <th scope="col">{texts.kept}</th>
              <th scope="col">{texts.since}</th>
              <th scope="col">{texts.soon}</th>
              <th scope="col">
                <span className="visually-hidden">{texts.actions}</span>
              </th>
            </tr>
          </thead>
          <tbody>
            {all.map((one) => (
              <Type key={one.object} {...one} shown={one.object === shown} />
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}

function Type({
  object,
  names,
  years,
  since,
  personal,
  soon,
  undated,
  archived,
  shown,
}: KeptRecords & { shown: boolean }) {
  const texts = t.retention;
  const { path } = useTenant();
  const name = named(names);
  return (
    <tr>
      <th scope="row">
        <strong>{name}</strong>
        {archived && <span className="chip inactive">{texts.archived}</span>}
      </th>
      <td>
        {years === null ? (
          <span className={personal > 0 ? "chip to-change" : "muted"}>{texts.noLimit}</span>
        ) : (
          texts.years(years)
        )}
      </td>
      <td>{years === null ? "—" : since ? named(since) : texts.lastActivity}</td>
      <td>
        {years === null ? (
          <span className="muted">{personal > 0 ? texts.personal(personal) : "—"}</span>
        ) : (
          <span className="lines">
            {soon > 0 ? (
              <Link
                to={{ search: `?${new URLSearchParams({ [TYPE]: object })}` }}
                aria-label={texts.see(name, soon)}
                aria-current={shown ? "true" : undefined}
              >
                {texts.records(soon)}
              </Link>
            ) : (
              <span className="muted">{texts.none}</span>
            )}
            {undated > 0 && since && (
              <span className="muted">{texts.undated(undated, named(since))}</span>
            )}
          </span>
        )}
      </td>
      <td>
        {/* That of the contacts is set below. An archived one is restored first. */}
        {object !== CONTACTS.one && !archived && (
          <Link to={path(pathTo(object))} aria-label={texts.setFor(name)}>
            {texts.set}
          </Link>
        )}
      </td>
    </tr>
  );
}

const actionOf = (actions: Action<KeepAction>[], key: KeepAction) =>
  actions.find((action) => action.key === key);

/** The records of a type that leave if nothing happens, the first ones first. */
function Soon({ object }: { object: string }) {
  const texts = t.retention;
  const { tenant, api, perform } = useTenant();
  const [page, setPage] = useState(0);
  const query = new URLSearchParams({ limit: `${PAGE}`, offset: `${page * PAGE}` });
  const address = `${ADDRESS}/${encodeURIComponent(object)}`;
  const shown = useQuery({
    queryKey: [tenant.id, RETENTION, object, `${query}`],
    queryFn: () => api<LeavingRecords>("GET", `${address}?${query}`),
    // Each page follows the one before, without a blank between them.
    placeholderData: (before) => before,
  });
  const keepAll = useRecordChange({ name: object }, (action: Action<KeepAction>) =>
    perform<void>(action, "POST", `${address}/keep`),
  );
  if (shown.error) return <LoadFailure error={shown.error} retry={() => void shown.refetch()} />;
  if (!shown.data) return <Loading />;
  const { soon, items, actions, names, since, empties } = shown.data;
  // The last ones may have been kept.
  if (page > 0 && items.length === 0 && !shown.isFetching) setPage(page - 1);
  const all = actionOf(actions, "keep_all");
  return (
    <section className="card stack" aria-labelledby="leaving">
      <div className="row apart">
        <div className="lines">
          <h2 id="leaving">{named(names)}</h2>
          <span className="muted">{soon === 0 ? texts.nobody : texts.told(soon, empties)}</span>
        </div>
        {all && (
          <Button writes busy={keepAll.isPending} onClick={() => keepAll.mutate(all)}>
            {ownName(all.names)}
          </Button>
        )}
      </div>
      <ErrorNote error={keepAll.error} />
      {items.length > 0 && (
        <ul className="stack tight">
          {items.map((one) => (
            <Leaving
              key={one.id}
              {...one}
              object={object}
              since={since && named(since)}
              empties={empties}
            />
          ))}
        </ul>
      )}
      <Pages total={soon} page={page} onPage={setPage} />
    </section>
  );
}

function Leaving({
  object,
  since,
  empties,
  id,
  name,
  last_at,
  date,
  due_at,
  actions,
}: LeavingRecord & { object: string; since: string | null; empties: boolean }) {
  const texts = t.retention;
  const { path, perform } = useTenant();
  const kind = useKinds().data?.find((one) => one.name === object);
  const keep = actionOf(actions, "keep");
  const keeping = useRecordChange({ name: object }, (action: Action<KeepAction>) =>
    perform<void>(action, "POST", `${ADDRESS}/${encodeURIComponent(object)}/${id}/keep`),
  );
  const last =
    date && since
      ? texts.dateOn(since, calendarDate(date))
      : texts.activityOn(dayAndYearOf(last_at));
  return (
    <li className="stack tight">
      <div className="row apart">
        <span className="lines grow sentence">
          {/* Those of an archived type cannot be opened. */}
          {kind ? (
            <Link to={path(`${kind.path}/${id}`)}>
              <strong>{name}</strong>
            </Link>
          ) : (
            <strong>{name}</strong>
          )}
          <span className="muted">
            {last} {texts.dueOn(dayAndYearOf(due_at), empties)}
          </span>
        </span>
        {keep && (
          <Button
            writes
            busy={keeping.isPending}
            aria-label={`${ownName(keep.names)}${t.common.colon}${name}`}
            onClick={() => keeping.mutate(keep)}
          >
            {ownName(keep.names)}
          </Button>
        )}
      </div>
      <ErrorNote error={keeping.error} />
    </li>
  );
}
