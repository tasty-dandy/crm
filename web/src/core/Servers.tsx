import { useQuery } from "@tanstack/react-query";
import { Link } from "react-router";
import type { DatabaseServer } from "../api/types/DatabaseServer.ts";
import { t } from "../i18n/index.ts";
import { LinkButton, LoadFailure, Loading, usePageTitle } from "../ui/controls.tsx";
import { moment, size } from "../ui/format.ts";
import { Icon } from "../ui/Icon.tsx";
import { IconTile } from "../ui/tiles.tsx";
import { GIGABYTE, SERVERS_PAGE, serversQuery, spaceOf } from "./servers.ts";

/** Servers that hold the databases of the companies. That of the CRM comes first. */
export function Servers() {
  usePageTitle(t.servers.title);
  const servers = useQuery(serversQuery);
  return (
    <div className="stack">
      <div className="row apart">
        <div className="page-title">
          <IconTile icon="database" color="orange" size="large" />
          <h1>{t.servers.title}</h1>
        </div>
        <LinkButton primary to={`${SERVERS_PAGE}/nouveau`}>
          <Icon name="plus" />
          {t.servers.add}
        </LinkButton>
      </div>
      <p className="muted">{t.servers.intro}</p>
      {servers.data ? (
        <ul className="stack tight">
          {servers.data.map((server) => (
            <li key={server.id} className="card server">
              <Summary server={server} />
            </li>
          ))}
        </ul>
      ) : servers.error ? (
        <LoadFailure error={servers.error} retry={() => void servers.refetch()} />
      ) : (
        <Loading />
      )}
    </div>
  );
}

function Summary({ server }: { server: DatabaseServer }) {
  const page = `${SERVERS_PAGE}/${server.id}`;
  return (
    <>
      <div className="lines">
        <h2>{server.name}</h2>
        <span className="muted">{server.host ?? t.servers.main}</span>
      </div>
      <div className="stack tight">
        <Space server={server} />
        <span className="lines muted">
          <span>{server.databases ? t.servers.count(server.databases) : t.servers.none}</span>
          {server.allocated_gb > 0 && (
            <span>{t.customers.allocated(size(server.allocated_gb * GIGABYTE))}</span>
          )}
          {server.unreachable_since && (
            <span>{t.servers.since(moment(server.unreachable_since))}</span>
          )}
        </span>
      </div>
      <div className="lines">
        <Reachable server={server} />
        {server.space_gb === null ? (
          <Link to={`${page}/modifier`} aria-label={t.common.editThis(server.name)}>
            {t.common.edit}
          </Link>
        ) : null}
        <Link to={page} aria-label={t.servers.seeOf(server.name)}>
          {t.servers.see}
        </Link>
      </div>
    </>
  );
}

export function Reachable({ server }: { server: DatabaseServer }) {
  return server.unreachable_since ? (
    <span className="chip prospect">{t.servers.unreachable}</span>
  ) : (
    <span className="chip customer">{t.servers.reachable}</span>
  );
}

function Space({ server }: { server: DatabaseServer }) {
  const space = spaceOf(server);
  if (server.used === null) return <strong>{t.servers.unknownSpace}</strong>;
  if (space === null) {
    return (
      <span className="lines">
        <strong>{t.servers.noSpace}</strong>
        <span className="muted">{t.servers.used(size(server.used))}</span>
      </span>
    );
  }
  const free = space - server.used;
  return (
    <>
      <strong>{free > 0 ? t.servers.freeOf(size(free), size(space)) : t.servers.full}</strong>
      <Gauge used={server.used} space={space} />
    </>
  );
}

/** The text next to it tells the same. */
export function Gauge({
  used,
  space,
  look = used < space ? "" : "full",
}: {
  used: number;
  space: number;
  look?: "" | "full" | "grave";
}) {
  return (
    <div className={`gauge ${look}`} aria-hidden="true">
      <span style={{ width: `${Math.min(100, (used / space) * 100)}%` }} />
    </div>
  );
}
