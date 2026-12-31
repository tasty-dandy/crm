import { useQuery, useQueryClient } from "@tanstack/react-query";
import { type ReactNode, useRef, useState } from "react";
import { Navigate, useParams } from "react-router";
import type { CopyInput } from "../api/types/CopyInput.ts";
import type { CopyOffer } from "../api/types/CopyOffer.ts";
import type { Environment } from "../api/types/Environment.ts";
import type { Environments } from "../api/types/Environments.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { problemOf, textOf } from "../i18n/messages.ts";
import {
  BackLink,
  Button,
  Dialog,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  Radios,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../ui/controls.tsx";
import { dayOf, moment, size } from "../ui/format.ts";
import { Backups } from "./Backups.tsx";
import { Batch } from "./Batch.tsx";
import { WithEnvironments } from "./Environments.tsx";
import {
  environmentName,
  ENVIRONMENTS_PAGE,
  isAhead,
  numberOf,
  pageOf,
  REPOSITORY_PAGE,
  versionName,
} from "./environments.ts";
import { VersionTile } from "./EnvironmentTile.tsx";
import { GeneralLink } from "./moves.tsx";
import { profileQuery, useRefreshAccess } from "./queries.ts";
import { GIGABYTE } from "./servers.ts";
import { useTenant } from "./tenant.ts";
import { CatchUp, isBehind, ToProduction, UpdateNote } from "./Update.tsx";

/** One that is open. Back to the list if it is gone, or still being made. */
export function WithOne({
  children,
}: {
  children: (one: Environment, all: Environments) => ReactNode;
}) {
  const { id } = useParams();
  const { path } = useTenant();
  return (
    <WithEnvironments>
      {(all) => {
        const one = all.environments.find((other) => other.id === id);
        return one?.open ? children(one, all) : <Navigate to={path(ENVIRONMENTS_PAGE)} replace />;
      }}
    </WithEnvironments>
  );
}

/** What can be given to a new copy. Only asked from the production. */
function useCopyOffer() {
  const { tenant, api, production } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "copy-offer"],
    queryFn: () => api<CopyOffer>("GET", "/environments/copies"),
    enabled: tenant.is_admin && !production,
  });
}

export function EnvironmentPage() {
  return <WithOne>{(one, all) => <Shown one={one} all={all} />}</WithOne>;
}

function Shown({ one, all }: { one: Environment; all: Environments }) {
  const texts = t.environments;
  const { tenant, path, production } = useTenant();
  const offer = useCopyOffer();
  const name = environmentName(one);
  usePageTitle(name);
  const source = all.environments.find(({ id }) => id === one.source_id);
  const main = all.environments[0];
  return (
    <>
      <BackLink to={path(ENVIRONMENTS_PAGE)}>{texts.title}</BackLink>
      <div className="page-title">
        <VersionTile version={one.version} production={main} />
        <h2>{name}</h2>
      </div>
      <UpdateNote all={all} />
      <section className="card">
        <dl className="halves">
          <Fact label={texts.connection}>{one.connection}</Fact>
          <Fact label={texts.database}>{one.database}</Fact>
          {one.branch && <Fact label={texts.branch}>{one.branch}</Fact>}
          <Fact
            label={texts.size}
            note={
              one.production_id && offer.data?.space_gb
                ? texts.copiesUse(size(offer.data.used), size(offer.data.space_gb * GIGABYTE))
                : null
            }
          >
            {one.bytes === null ? texts.unknownSize : size(one.bytes)}
          </Fact>
          {one.production_id && (
            <Fact label={texts.copyOf}>
              {source ? `${environmentName(source)}, ` : ""}
              {dayOf(one.created_at)}
            </Fact>
          )}
        </dl>
      </section>
      {one.batch && one.id !== tenant.id && (
        <p className="banner warm">
          <span>
            <strong>{texts.changing}.</strong>{" "}
            {texts.startedBy(one.batch.author, moment(one.batch.opened_at))} {texts.copyLater}
          </span>
        </p>
      )}
      {production && one.id === tenant.id ? (
        isBehind(one, all) ? (
          <CatchUp copy={one} all={all} />
        ) : (
          <Batch />
        )
      ) : production ? (
        <p className="muted">{texts.fromProduction}</p>
      ) : (
        <div className="row">
          {!one.batch && (
            <LinkButton primary={!isAhead(one, all)} writes to={path(`${pageOf(one)}/copier`)}>
              {texts.createCopy}
            </LinkButton>
          )}
          {one.id !== tenant.id && one.member && (
            <GeneralLink className="button secondary" page={`/${one.slug}`}>
              {texts.open}
            </GeneralLink>
          )}
          {one.id !== tenant.id && <DeleteCopy copy={one} all={all} />}
        </div>
      )}
      <ToProduction copy={one} all={all} />
      {one.id !== tenant.id && !one.member && <p className="muted">{texts.notMember}</p>}
      {!production && !one.production_id && all.versions.length > 0 && <Backups all={all} />}
      {all.versions.length > 0 && (
        <section className="card stack">
          <h2>{texts.versions}</h2>
          <ul className="versions">
            {all.versions.map((version) => {
              const there = all.environments.filter(
                (other) => other.version?.number === version.number,
              );
              return (
                <li key={version.number} className="row apart">
                  <span className="identity">
                    <VersionTile version={version} production={main} used={there.length > 0} />
                    <span className="lines grow">
                      <strong>{versionName(version)}</strong>
                      <span className="muted">
                        {[
                          version.changes !== null && texts.changes(version.changes),
                          version.changes !== null && version.author,
                          version.sent ? moment(version.created_at) : texts.waiting,
                        ]
                          .filter(Boolean)
                          .join(" · ")}
                      </span>
                    </span>
                  </span>
                  <span className="row">
                    {there.map((other) => (
                      <span
                        key={other.id}
                        className={`chip ${version.number === main?.version?.number ? "inactive" : "customer"}`}
                      >
                        {environmentName(other)}
                      </span>
                    ))}
                  </span>
                </li>
              );
            })}
          </ul>
        </section>
      )}
    </>
  );
}

/** Its database goes away, not what was learnt there: the versions stay. */
function DeleteCopy({ copy, all }: { copy: Environment; all: Environments }) {
  const texts = t.environments;
  const { api } = useTenant();
  const refresh = useRefreshAccess();
  const queryClient = useQueryClient();
  const [asked, setAsked] = useState(false);
  const remove = useAction({
    mutationFn: () => api<Environments>("DELETE", `/environments/${copy.id}`),
    // The screen leaves by itself once the copy is no longer open.
    onSettled: () =>
      Promise.all([refresh(), queryClient.invalidateQueries({ queryKey: profileQuery.queryKey })]),
  });
  const shared = all.environments.some(
    (other) => other.id !== copy.id && numberOf(other) >= numberOf(copy),
  );
  return (
    <>
      <Button onClick={() => setAsked(true)}>{texts.deleteCopy}</Button>
      {asked && (
        <Dialog title={texts.deleteTitle(copy.name)} onClose={() => setAsked(false)}>
          <p>{texts.deleteHelp}</p>
          {copy.batch && (
            <p>
              <strong>{texts.deleteChanging}</strong>
            </p>
          )}
          {!shared && copy.version && (
            <p>
              <strong>{texts.deleteLast(copy.version.number)}</strong>
            </p>
          )}
          <p className="muted">{texts.deleteKeeps}</p>
          <ErrorNote error={remove.error} />
          <div className="row">
            <Button onClick={() => setAsked(false)}>{t.common.cancel}</Button>
            <Button primary busy={remove.isPending} onClick={() => remove.mutate()}>
              {texts.deleteForGood}
            </Button>
          </div>
        </Dialog>
      )}
    </>
  );
}

function Fact({
  label,
  note,
  children,
}: {
  label: string;
  note?: string | null;
  children: ReactNode;
}) {
  return (
    <div className="lines">
      <dt className="muted">{label}</dt>
      <dd className="lines">
        <strong>{children}</strong>
        {note && <span className="muted">{note}</span>}
      </dd>
    </div>
  );
}

export function NewCopyPage() {
  usePageTitle(t.environments.createCopy);
  const { path, production } = useTenant();
  if (production) return <Navigate to={path(ENVIRONMENTS_PAGE)} replace />;
  return <WithOne>{(one, all) => <NewCopy source={one} all={all} />}</WithOne>;
}

function NewCopy({ source, all }: { source: Environment; all: Environments }) {
  const texts = t.environments;
  const { path } = useTenant();
  const offer = useCopyOffer();
  const { version } = source;
  return (
    <>
      <BackLink to={path(pageOf(source))}>{environmentName(source)}</BackLink>
      <section className="card stack edit">
        <h2>{texts.createCopy}</h2>
        <div className="row">
          <VersionTile version={version} production={all.environments[0]} />
          <span className="lines">
            <strong>{texts.copyOfThis(environmentName(source))}</strong>
            {version && <span className="muted">{versionName(version)}</span>}
          </span>
        </div>
        {offer.data ? (
          offer.data.refusal ? (
            <Refused offer={offer.data} />
          ) : (
            <Form source={source} offer={offer.data} />
          )
        ) : offer.error ? (
          <LoadFailure error={offer.error} retry={() => void offer.refetch()} />
        ) : (
          <Loading />
        )}
      </section>
    </>
  );
}

/** What is missing, and whom to ask for it. */
function Refused({ offer: { refusal } }: { offer: CopyOffer }) {
  const { path } = useTenant();
  if (!refusal) return null;
  return (
    <>
      <p className="banner warm">
        <span>{textOf(refusal)}</span>
      </p>
      {refusal.reason === "no_repository" && (
        <div className="row">
          <LinkButton primary writes to={path(REPOSITORY_PAGE)}>
            {t.environments.link}
          </LinkButton>
        </div>
      )}
    </>
  );
}

function Form({ source, offer }: { source: Environment; offer: CopyOffer }) {
  const texts = t.environments;
  const { tenant, api, path } = useTenant();
  const refresh = useRefreshAccess();
  const { servers, copies, count, space_gb, used } = offer;
  const [name, setName] = useState("");
  const [server, setServer] = useState(servers.find(({ problem }) => !problem)?.id ?? null);
  const toSave = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(name !== "", toSave);
  const create = useAction({
    mutationFn: (body: CopyInput) => api<Environments>("POST", "/environments", body),
    onSuccess: () => {
      unsaved.release();
      return refresh();
    },
    onDone: () => unsaved.leave(path(ENVIRONMENTS_PAGE), { replace: true }),
  });
  const problems = {
    name: problemOf(create.error, "name"),
    server: problemOf(create.error, "server_id"),
  };
  const space = (space_gb ?? 0) * GIGABYTE;
  const left = [
    copies !== null && texts.copiesLeft(copies - count, copies),
    space_gb !== null && texts.spaceLeft(size(Math.max(0, space - used)), size(space)),
  ].filter((part) => part !== false);
  return (
    <form
      ref={toSave}
      className="stack"
      onSubmit={(event) => {
        event.preventDefault();
        if (server) create.mutate({ name, source_id: source.id, server_id: server });
      }}
    >
      {left.length > 0 && (
        <p>
          <strong>{texts.left(left)}</strong>
        </p>
      )}
      <TextInput
        label={texts.copyName}
        placeholder={texts.copyNameExample}
        required
        autoComplete="off"
        value={name}
        onChange={setName}
        error={problems.name}
      />
      <Radios
        label={texts.copyConnection}
        value={server}
        onChange={setServer}
        error={problems.server}
        options={servers.map(({ id, name, problem, environments, production }) => ({
          value: id,
          label: name,
          help: problem
            ? problem.reason === "server_unreachable"
              ? texts.serverSilent
              : texts.serverProblem
            : texts.environmentsThere(environments, tenant.name, production),
          disabled: problem !== null,
          aside: (
            <span className={`chip ${problem ? "inactive" : "customer"}`}>
              {problem ? texts.unavailable : texts.available}
            </span>
          ),
        }))}
      />
      <p className="muted">{texts.copyHelp(environmentName(source))}</p>
      <p className="muted">{texts.locksHelp}</p>
      {!problems.name && !problems.server && <ErrorNote error={create.error} />}
      <div className="row">
        <Button type="submit" primary busy={create.isPending} idle={!server}>
          {texts.createThisCopy}
        </Button>
        <LinkButton to={path(pageOf(source))}>{t.common.cancel}</LinkButton>
      </div>
      {unsaved.dialog}
    </form>
  );
}
