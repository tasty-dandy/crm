import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useNavigate, useParams } from "react-router";
import { request } from "../api/client.ts";
import type { DatabaseServer } from "../api/types/DatabaseServer.ts";
import type { ServerContent } from "../api/types/ServerContent.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import {
  BackLink,
  Button,
  Dialog,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  LOCK_NOTE,
  usePageTitle,
} from "../ui/controls.tsx";
import { moment, size } from "../ui/format.ts";
import { Gauge, Reachable } from "./Servers.tsx";
import { GIGABYTE, SERVERS_PAGE, serverQuery, serversQuery, spaceOf } from "./servers.ts";

/** The databases of the CRM on a server, and the room that is left. */
export function ServerPage() {
  const content = useQuery(serverQuery(useParams()["id"]!));
  usePageTitle(content.data?.server.name ?? t.servers.title);
  return (
    <div className="stack">
      <BackLink to={SERVERS_PAGE}>{t.servers.back}</BackLink>
      {content.data ? (
        <Content content={content.data} />
      ) : content.error ? (
        <LoadFailure error={content.error} retry={() => void content.refetch()} />
      ) : (
        <Loading />
      )}
    </div>
  );
}

function Content({ content: { server, databases } }: { content: ServerContent }) {
  const [removing, setRemoving] = useState(false);
  const used = databases.length > 0;
  const allocated = server.allocated_gb > 0;
  return (
    <>
      <div className="row apart">
        <div className="page-title">
          <h1>{server.name}</h1>
          <Reachable server={server} />
        </div>
        <div className="row">
          <LinkButton to={`${SERVERS_PAGE}/${server.id}/modifier`}>{t.common.edit}</LinkButton>
          {server.host !== null && (
            <Button locked={used || allocated} onClick={() => setRemoving(true)}>
              {t.servers.remove}
            </Button>
          )}
        </div>
      </div>
      {server.host !== null && (used || allocated) && (
        <p id={LOCK_NOTE} className="muted">
          {used ? t.servers.inUse : t.customers.inUse}
        </p>
      )}
      <section className="card stack tight">
        <Space server={server} />
        {allocated && (
          <p className="muted">
            {t.customers.allocated(size(server.allocated_gb * GIGABYTE))}
          </p>
        )}
      </section>
      <section className="card stack">
        <h2>{used ? t.servers.count(databases.length) : t.servers.none}</h2>
        {used && (
          <ul className="databases">
            {databases.map(({ name, tenant, size: bytes }) => (
              <li key={name} className="row apart">
                <span className="grow lines">
                  <strong>{tenant ?? t.servers.system}</strong>
                  <span className="muted">{name}</span>
                </span>
                <strong>{bytes === null ? t.servers.unknownSize : size(bytes)}</strong>
              </li>
            ))}
          </ul>
        )}
      </section>
      {removing && <Remove server={server} onClose={() => setRemoving(false)} />}
    </>
  );
}

function Space({ server }: { server: DatabaseServer }) {
  const { used, unreachable_since } = server;
  const space = spaceOf(server);
  if (used === null) {
    return (
      <>
        <h2>{t.servers.unknownSpace}</h2>
        {unreachable_since && (
          <p className="muted">{t.servers.since(moment(unreachable_since))}</p>
        )}
      </>
    );
  }
  if (space === null) {
    return (
      <>
        <h2>{t.servers.used(size(used))}</h2>
        <p className="muted">{t.servers.noSpaceHelp}</p>
      </>
    );
  }
  return (
    <>
      <div className="row apart">
        <h2>{used < space ? t.servers.free(size(space - used)) : t.servers.full}</h2>
        <span className="muted">{t.servers.usedOf(size(used), size(space))}</span>
      </div>
      <Gauge used={used} space={space} />
    </>
  );
}

function Remove({ server, onClose }: { server: DatabaseServer; onClose: () => void }) {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const remove = useAction({
    mutationFn: () => request("DELETE", `/auth/servers/${server.id}`),
    onSuccess: () => {
      queryClient.setQueryData(serversQuery.queryKey, (known) =>
        known?.filter(({ id }) => id !== server.id),
      );
    },
    onDone: () => void navigate(SERVERS_PAGE, { replace: true }),
  });
  return (
    <Dialog title={t.servers.removing(server.name)} onClose={onClose}>
      <p>{t.servers.removingHelp}</p>
      <ErrorNote error={remove.error} />
      <div className="row">
        <Button primary busy={remove.isPending} onClick={() => remove.mutate()}>
          {t.servers.removeThis}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}
