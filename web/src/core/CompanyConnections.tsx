/** Every program that works for someone in the company, for whoever manages them. */
import { type ReactNode, useState } from "react";
import { Link, useParams, useSearchParams } from "react-router";
import { ApiError } from "../api/error.ts";
import type { Connection } from "../api/types/Connection.ts";
import type { ConnectionDetail } from "../api/types/ConnectionDetail.ts";
import type { OwnedConnection } from "../api/types/OwnedConnection.ts";
import { t } from "../i18n/index.ts";
import { capital } from "../i18n/words.ts";
import { SearchBox } from "../modules/records/SearchBox.tsx";
import {
  BackLink,
  Button,
  LinkButton,
  LoadFailure,
  Loading,
  LockNote,
  Opener,
  usePageTitle,
} from "../ui/controls.tsx";
import { calendarDate, moment, timeOf } from "../ui/format.ts";
import { COMPANY_CONNECTIONS_PAGE, isCuttable, MANAGE_CONNECTIONS } from "./apiAccess.ts";
import { ApiLimitForm } from "./ApiLimitForm.tsx";
import { Cutting, StateChip } from "./Connections.tsx";
import { useCompanyConnections, useConnection, useGrants } from "./queries.ts";
import { summaryOf, useRights } from "./roles.ts";
import { useTenant } from "./tenant.ts";
import { todayIn } from "./timezones.ts";

const PAGE = 25;
const KINDS = ["key", "agent"] as const;
const STATES = ["active", "suspended", "ended", "cut"] as const;
/** In the address, for those in any state. Without it, only those that work. */
const ALL = "tous";

export function CompanyConnections() {
  return (
    <Managed>
      <List />
      <ApiLimitForm />
    </Managed>
  );
}

export function CompanyConnection() {
  const { id } = useParams();
  return (
    <Managed>
      <One key={id} id={id!} />
    </Managed>
  );
}

function Managed({ children }: { children: ReactNode }) {
  const { tenant, can } = useTenant();
  usePageTitle(t.connections.title);
  if (can(MANAGE_CONNECTIONS)) return children;
  return (
    <LockNote title={t.failures.forbidden}>
      {t.common.askAccess(t.connections.toOpen, tenant.name)}
    </LockNote>
  );
}

function List() {
  const texts = t.connections;
  const [params, setParams] = useSearchParams();
  const [cutting, setCutting] = useState<OwnedConnection | null>(null);
  const value = (name: string) => params.get(name) ?? "";
  const page = Math.max(1, Math.trunc(Number(value("page"))) || 1);
  const state = value("etat") || "active";
  const query = new URLSearchParams({ limit: `${PAGE}`, offset: `${(page - 1) * PAGE}` });
  if (value("recherche")) query.set("search", value("recherche"));
  if (value("type")) query.set("kind", value("type"));
  if (state !== ALL) query.set("state", state);
  const connections = useCompanyConnections(query.toString());
  const found = connections.data;
  const set = (name: string, value: string, replace = false) =>
    setParams(
      (current) => {
        if (value) current.set(name, value);
        else current.delete(name);
        current.delete("page");
        return current;
      },
      { replace },
    );
  const address = (target: number) => {
    const next = new URLSearchParams(params);
    if (target > 1) next.set("page", String(target));
    else next.delete("page");
    return `?${next}`;
  };
  if (found && !found.has_any) return <None />;
  const pages = Math.ceil((found?.total ?? 0) / PAGE);
  return (
    <>
      <h2>{texts.title}</h2>
      <search className="row filters">
        <SearchBox
          label={texts.search}
          value={value("recherche")}
          onChange={(value) => set("recherche", value, true)}
        />
        <select
          aria-label={t.access.kind}
          value={value("type")}
          onChange={({ target }) => set("type", target.value)}
        >
          <option value="">{texts.anyKind}</option>
          {KINDS.map((kind) => (
            <option key={kind} value={kind}>
              {t.access.kinds[kind]}
            </option>
          ))}
        </select>
        <select
          aria-label={t.access.state}
          value={state}
          onChange={({ target }) => set("etat", target.value === "active" ? "" : target.value)}
        >
          {STATES.map((one) => (
            <option key={one} value={one}>
              {texts.filters[one]}
            </option>
          ))}
          <option value={ALL}>{texts.filters.all}</option>
        </select>
      </search>
      {!found ? (
        connections.error ? (
          <LoadFailure error={connections.error} retry={() => void connections.refetch()} />
        ) : (
          <Loading />
        )
      ) : found.total === 0 ? (
        <div className="card centered">
          <h2>{texts.noMatch}</h2>
          <p className="muted">{texts.noMatchHelp}</p>
          <Button onClick={() => setParams({ etat: ALL })}>{texts.seeAll}</Button>
        </div>
      ) : (
        <div className={`card table-card${connections.isPlaceholderData ? " stale" : ""}`}>
          <div className="scroll">
            <Table connections={found.items} cut={setCutting} />
          </div>
        </div>
      )}
      <div className="row apart">
        <output className="muted">{found && texts.count(found.total)}</output>
        {(pages > 1 || page > 1) && (
          <nav aria-label={t.records.pages} className="row">
            {page > 1 && (
              <Link to={address(Math.max(1, Math.min(page - 1, pages)))}>{t.records.previous}</Link>
            )}
            <span>{t.records.page(page, pages)}</span>
            {page < pages && <Link to={address(page + 1)}>{t.records.next}</Link>}
          </nav>
        )}
      </div>
      {cutting && (
        <Cutting connection={cutting} owner={cutting.owner} onClose={() => setCutting(null)} />
      )}
    </>
  );
}

function None() {
  const texts = t.connections;
  const { tenant, path } = useTenant();
  const right = (name: "api.connect_agent" | "api.create_key") =>
    t.arrange.quoted(capital(t.permissions[name]));
  return (
    <>
      <h2>{texts.title}</h2>
      <div className="card centered">
        <h2>{texts.none}</h2>
        <p className="muted">
          {texts.noneHelp(right("api.connect_agent"), right("api.create_key"))}
        </p>
        {tenant.is_admin && (
          <LinkButton to={path("reglages/roles")}>{texts.openRoles}</LinkButton>
        )}
      </div>
    </>
  );
}

const lastCall = ({ last_used_at }: Connection) =>
  last_used_at ? moment(last_used_at) : t.access.never;

function Table({
  connections,
  cut,
}: {
  connections: OwnedConnection[];
  cut: (connection: OwnedConnection) => void;
}) {
  const texts = t.access;
  const { path } = useTenant();
  return (
    <table aria-label={t.connections.title}>
      <thead>
        <tr>
          <th scope="col">{t.common.name}</th>
          <th scope="col">{texts.kind}</th>
          <th scope="col">{t.connections.owner}</th>
          <th scope="col">{texts.profile}</th>
          <th scope="col">{texts.lastCall}</th>
          <th scope="col">{texts.state}</th>
          <th scope="col">
            <span className="visually-hidden">{texts.cut}</span>
          </th>
        </tr>
      </thead>
      <tbody>
        {connections.map((one) => (
          <tr key={one.id} className="opens">
            <th scope="row">
              <strong>
                <Opener to={path(`${COMPANY_CONNECTIONS_PAGE}/${one.id}`)}>{one.name}</Opener>
              </strong>
            </th>
            <td data-label={texts.kind}>{texts.kinds[one.kind]}</td>
            <td data-label={t.connections.owner}>{one.owner}</td>
            <td data-label={texts.profile}>{one.access_profile ?? "–"}</td>
            <td data-label={texts.lastCall}>{lastCall(one)}</td>
            <td data-label={texts.state}>
              <StateChip connection={one} />
            </td>
            <td>
              {isCuttable(one) && (
                <Button danger aria-label={texts.cutOne(one.name)} onClick={() => cut(one)}>
                  {texts.askCut}
                </Button>
              )}
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function One({ id }: { id: string }) {
  const { path } = useTenant();
  const connection = useConnection(id);
  const { data, error } = connection;
  const unknown = error instanceof ApiError && [404, 422].includes(error.status);
  return (
    <>
      <BackLink to={path(COMPANY_CONNECTIONS_PAGE)}>{t.connections.all}</BackLink>
      {data ? (
        <Detail connection={data} />
      ) : unknown ? (
        <h2>{t.connections.gone}</h2>
      ) : error ? (
        <LoadFailure error={error} retry={() => void connection.refetch()} />
      ) : (
        <Loading />
      )}
    </>
  );
}

function Detail({ connection }: { connection: ConnectionDetail }) {
  const texts = t.connections;
  const { tenant } = useTenant();
  const [cutting, setCutting] = useState(false);
  const { owner, state, last_day } = connection;
  const day = (iso: string) => calendarDate(todayIn(tenant.timezone, new Date(iso)));
  const works = isCuttable(connection);
  return (
    <section className="card stack">
      <div className="row">
        <h2>{connection.name}</h2>
        <StateChip connection={{ ...connection, cut_by: null }} />
      </div>
      <p>{texts.made[connection.kind](owner, day(connection.created_at))}</p>
      {state === "suspended" && <p className="banner alert">{texts.suspended(owner)}</p>}
      {connection.cut_at && (
        <p className="banner plain">{texts.cutOn(day(connection.cut_at), connection.cut_by)}</p>
      )}
      {connection.refused_today > 0 && connection.last_refused_at && (
        <p className="banner warm">
          {texts.refused(connection.refused_today, timeOf(connection.last_refused_at))}
        </p>
      )}
      <dl>
        <dt>{t.access.profile}</dt>
        <dd>{connection.access_profile ?? "–"}</dd>
        <dt>{state === "suspended" ? texts.wouldDo : texts.may}</dt>
        <dd>{works ? <Allowed connection={connection} /> : texts.over}</dd>
        <dt>{t.access.end}</dt>
        <dd>{last_day ? calendarDate(last_day) : t.access.endless}</dd>
        <dt>{t.access.lastCall}</dt>
        <dd>{lastCall(connection)}</dd>
      </dl>
      {works && (
        <>
          <p className="muted">{texts.limited(owner)}</p>
          <div className="row">
            <Button danger onClick={() => setCutting(true)}>
              {t.access.askCut}
            </Button>
          </div>
        </>
      )}
      {cutting && (
        <Cutting connection={connection} owner={owner} onClose={() => setCutting(false)} />
      )}
    </section>
  );
}

function Allowed({ connection }: { connection: ConnectionDetail }) {
  const grants = useGrants();
  const rights = useRights(grants.data ?? []);
  if (grants.data) return summaryOf(connection, rights);
  if (!grants.error) return <Loading />;
  return <LoadFailure error={grants.error} retry={() => void grants.refetch()} />;
}
