import { useMutation, useQuery } from "@tanstack/react-query";
import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import { Link, Navigate } from "react-router";
import type { Environment } from "../api/types/Environment.ts";
import type { Environments } from "../api/types/Environments.ts";
import type { GitBranch } from "../api/types/GitBranch.ts";
import type { GitRepository } from "../api/types/GitRepository.ts";
import type { GitRepositoryInput } from "../api/types/GitRepositoryInput.ts";
import type { GitRepositoryWay } from "../api/types/GitRepositoryWay.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { problemOf, textOf } from "../i18n/messages.ts";
import {
  Button,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  PasswordInput,
  Select,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../ui/controls.tsx";
import { calendarDate, moment } from "../ui/format.ts";
import { Icon } from "../ui/Icon.tsx";
import {
  environmentName,
  expiryOf,
  ENVIRONMENTS_PAGE,
  pageOf,
  REPOSITORY_PAGE,
  versionName,
} from "./environments.ts";
import { VersionTile } from "./EnvironmentTile.tsx";
import { gitServiceOf } from "./gitServices.ts";
import { profileQuery, useEnvironments, useRefresh, useRefreshAccess } from "./queries.ts";
import { useTenant } from "./tenant.ts";
import { UpdateNote } from "./Update.tsx";

/** For administrators only: the frame of the settings says so to the others. */
export function WithEnvironments({ children }: { children: (all: Environments) => ReactNode }) {
  const { tenant } = useTenant();
  const environments = useEnvironments();
  useNewOnes(environments.data);
  if (!tenant.is_admin) return null;
  if (environments.data) return children(environments.data);
  return environments.error ? (
    <LoadFailure error={environments.error} retry={() => void environments.refetch()} />
  ) : (
    <Loading />
  );
}

/** A copy that has just opened is one more that the person may enter. */
function useNewOnes(all: Environments | undefined) {
  const profile = useQuery(profileQuery);
  const { refetch } = profile;
  const known = new Set(profile.data?.tenants.map(({ id }) => id));
  const missing = all?.environments
    .filter(({ id, open, member }) => open && member && !known.has(id))
    .map(({ id }) => id)
    .join();
  useEffect(() => {
    if (missing) void refetch();
  }, [missing, refetch]);
}

/** Where the tenant works and tries its settings, and the git repository that keeps them. */
export function EnvironmentsPage() {
  const texts = t.environments;
  usePageTitle(texts.title);
  const { production } = useTenant();
  return (
    <WithEnvironments>
      {(all) => (
        <>
          <p className="muted intro">{texts.intro}</p>
          <UpdateNote all={all} />
          <div className="environments">
            <Branch one={all.environments[0]!} all={all} />
          </div>
          {production ? null : all.repository ? (
            <Repository repository={all.repository} />
          ) : (
            <Missing />
          )}
        </>
      )}
    </WithEnvironments>
  );
}

/** One, then the copies made from it. */
function Branch({ one, all }: { one: Environment; all: Environments }) {
  const shown = new Set(all.environments.map(({ id }) => id));
  // The one that a copy was made from may be gone, or not be shown.
  const under = all.environments.filter(({ production_id, source_id }) =>
    production_id === null
      ? false
      : source_id && shown.has(source_id)
        ? source_id === one.id
        : one.production_id === null,
  );
  return (
    <>
      <Card one={one} main={all.environments[0]!} />
      {under.length > 0 && (
        <ul>
          {under.map((copy) => (
            <li key={copy.id}>
              <Branch one={copy} all={all} />
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

function Card({ one, main }: { one: Environment; main: Environment }) {
  const texts = t.environments;
  const { tenant, path } = useTenant();
  if (one.failure) return <FailedCopy copy={one} />;
  const { version } = one;
  const content = (
    <>
      <VersionTile version={version} production={main} />
      <span className="lines grow">
        <strong>{environmentName(one)}</strong>
        {one.open ? (
          <span className="muted">{version ? versionName(version) : texts.noVersion}</span>
        ) : (
          <span className="muted">{one.deleting ? texts.deleting : t.core.beingCreated}</span>
        )}
        <span className="muted">
          {version && !version.sent ? texts.waiting : texts.connectionOf(one.connection)}
        </span>
      </span>
    </>
  );
  if (!one.open) {
    return (
      <output className="choice">
        {content}
        <span className="spinner" aria-hidden="true" />
      </output>
    );
  }
  const chip = one.batch
    ? texts.changing
    : one.id === main.id
      ? one.id === tenant.id && tenant.settings_locked && texts.settingsLocked
      : version?.number === main.version?.number && texts.likeProduction;
  return (
    <Link className="choice" to={path(pageOf(one))}>
      {content}
      {chip && <span className={`chip ${one.batch ? "prospect" : "inactive"}`}>{chip}</span>}
      <Icon name="right" />
    </Link>
  );
}

function FailedCopy({ copy }: { copy: Environment }) {
  const { api, production } = useTenant();
  // The settings may be changed again once given up.
  const again = useRefreshAccess();
  const retry = useAction({
    mutationFn: () => api("POST", `/environments/${copy.id}/retry`),
    onSettled: again,
  });
  const giveUp = useAction({
    mutationFn: () => api("DELETE", `/environments/${copy.id}`),
    onSettled: again,
  });
  return (
    <div className="card stack tight failed">
      <div className="lines" role="alert">
        <strong>{copy.name}</strong>
        <span>{t.core.creationFailed}</span>
      </div>
      <p>
        {copy.failure === "unreachable" && `${t.core.serverSilent} `}
        {t.core.creationFailedHelp}
      </p>
      <ErrorNote error={retry.error ?? giveUp.error} />
      {!production && (
        <div className="row">
          <Button
            primary
            writes
            busy={retry.isPending}
            idle={giveUp.isPending}
            onClick={() => retry.mutate()}
          >
            {t.common.retry}
          </Button>
          <Button busy={giveUp.isPending} idle={retry.isPending} onClick={() => giveUp.mutate()}>
            {t.core.giveUp}
          </Button>
        </div>
      )}
    </div>
  );
}

function Missing() {
  const texts = t.environments;
  const { path } = useTenant();
  return (
    <section className="card stack">
      <h2>{texts.why}</h2>
      <p>{texts.whyHelp}</p>
      <p>{texts.neverRecords}</p>
      <div className="row">
        <LinkButton primary writes to={path(REPOSITORY_PAGE)}>
          {texts.link}
        </LinkButton>
      </div>
    </section>
  );
}

function Repository({ repository }: { repository: GitRepository }) {
  const texts = t.environments;
  const { api, path } = useTenant();
  const check = useAction({
    mutationFn: () => api<GitRepository>("POST", "/environments/repository/check"),
    onSettled: useRefresh(),
  });
  const { url, checked_at, problem, key_expires_on } = repository;
  const expiry = key_expires_on ? expiryOf(key_expires_on) : null;
  const expires =
    key_expires_on &&
    (expiry === "past" ? texts.keyExpired : texts.keyExpires)(calendarDate(key_expires_on));
  const warns = !problem && (expiry === "past" || expiry === "soon");
  return (
    <section className="card stack">
      <h2>{texts.repository}</h2>
      {problem && (
        <div role="alert" className="banner warm">
          <div className="lines">
            <strong>{texts.broken}</strong>
            <span>{textOf(problem)}</span>
            <span>{texts.workGoesOn}</span>
          </div>
        </div>
      )}
      {warns && (
        <div role="alert" className="banner warm">
          <div className="lines">
            <strong>{expires}</strong>
            <span>{texts.replaceKey}</span>
          </div>
        </div>
      )}
      <div className="row apart">
        <span className="lines grow sentence">
          <a href={url} target="_blank" rel="noreferrer">
            {url.replace(/^https:\/\//, "").replace(/\.git$/, "")}
          </a>
          <span className="muted">{texts.checkedOn(moment(checked_at))}</span>
          {expires && !warns && <span className="muted">{expires}</span>}
        </span>
        <span className="row">
          <Button writes busy={check.isPending} onClick={() => check.mutate()}>
            {texts.check}
          </Button>
          <LinkButton writes primary={Boolean(problem) || warns} to={path(REPOSITORY_PAGE)}>
            {t.common.edit}
          </LinkButton>
        </span>
      </div>
      <ErrorNote error={check.error} />
    </section>
  );
}

export function RepositoryPage() {
  usePageTitle(t.environments.repository);
  const { path, production } = useTenant();
  if (production) return <Navigate to={path(ENVIRONMENTS_PAGE)} replace />;
  return <WithEnvironments>{(all) => <Form all={all} />}</WithEnvironments>;
}

const CODE = { autoCapitalize: "none", autoComplete: "off", spellCheck: false };

/** That of the production, unless another one is chosen. */
const BRANCH = "crm";

/** Not the name of a branch. */
const NEW = "";

/** One that the repository has, or another to be made there. */
function BranchChoice({
  value,
  onChange,
  known,
  error,
}: {
  value: string;
  onChange: (branch: string) => void;
  known: GitBranch[] | undefined;
  error: string | null;
}) {
  const texts = t.environments;
  const [naming, setNaming] = useState(false);
  const has = (name: string) => known?.some((branch) => branch.name === name);
  const free = known?.filter((branch) => branch.free).map(({ name }) => name) ?? [];
  const made = [...new Set([BRANCH, value])].filter((name) => name && !has(name));
  return (
    <>
      <Select
        label={texts.workBranch}
        help={known ? texts.workBranchHelp : `${texts.workBranchHelp} ${texts.branchesLater}`}
        error={naming ? null : error}
        value={naming ? NEW : value}
        onChange={(branch) => {
          setNaming(branch === NEW);
          onChange(branch);
        }}
        options={[
          ...free.map((name) => ({ value: name, label: name })),
          ...(naming ? made.filter((name) => name === BRANCH) : made).map((name) => ({
            value: name,
            label: known ? texts.branchToMake(name) : name,
          })),
          { value: NEW, label: texts.newBranch },
          ...(known ?? [])
            .filter((branch) => !branch.free)
            .map(({ name }) => ({
              value: name,
              label: name,
              group: texts.takenBranches,
              disabled: true,
            })),
        ]}
      />
      {naming && (
        <TextInput
          label={texts.newBranchName}
          required
          {...CODE}
          value={value}
          onChange={onChange}
          error={error}
        />
      )}
    </>
  );
}

function Form({ all: { repository, environments } }: { all: Environments }) {
  const texts = t.environments;
  const { tenant, api, path } = useTenant();
  const refresh = useRefresh();
  // As it was when the form was opened.
  const [linked] = useState(repository !== null);
  const [initial] = useState({
    url: repository?.url ?? "",
    username: repository?.username ?? "",
    key: "",
    key_expires_on: repository?.key_expires_on ?? "",
    branch: (repository && environments[0]?.branch) ?? BRANCH,
  });
  const [typed, setTyped] = useState(initial);
  const toSave = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(JSON.stringify(typed) !== JSON.stringify(initial), toSave);
  const save = useAction({
    mutationFn: (body: GitRepositoryInput) =>
      api<GitRepository>("PUT", "/environments/repository", body),
    onSuccess: () => {
      unsaved.release();
      return refresh();
    },
    onDone: () => unsaved.leave(path(ENVIRONMENTS_PAGE), { replace: true }),
  });
  const branches = useMutation({
    mutationFn: (way: GitRepositoryWay) =>
      api<GitBranch[]>("POST", "/environments/repository/branches", way),
  });
  const { mutate: list } = branches;
  const { isError: refused, reset: forgive } = save;
  const asked = useRef("");
  // Once a field is left, rather than at each letter of a key.
  const look = useCallback(() => {
    const way = { url: typed.url.trim(), username: typed.username, key: typed.key || null };
    const reachable = way.url && (way.key || (linked && way.url === initial.url));
    if (!reachable || JSON.stringify(way) === asked.current) return;
    asked.current = JSON.stringify(way);
    // What was refused is not what is there now.
    if (refused) forgive();
    list(way);
  }, [refused, forgive, typed.url, typed.username, typed.key, linked, initial.url, list]);
  // Those of a repository that is linked are known from the start.
  const first = useRef(look);
  useEffect(() => first.current(), []);
  const input = (field: keyof typeof typed) => ({
    value: typed[field],
    onChange: (value: string) => setTyped((typed) => ({ ...typed, [field]: value })),
    error: problemOf(save.error, field) ?? problemOf(branches.error, field),
  });
  const service = gitServiceOf(typed.url, tenant.name);
  const inPlace = Object.keys(typed).some((field) => problemOf(save.error, field));
  return (
    <section className="card stack edit">
      <h2>{linked ? texts.editing : texts.link}</h2>
      <p className="muted">{texts.formHelp}</p>
      <form
        ref={toSave}
        className="stack"
        onSubmit={(event) => {
          event.preventDefault();
          save.mutate({
            ...typed,
            key: typed.key || null,
            key_expires_on: typed.key_expires_on || null,
          });
        }}
      >
        <TextInput
          label={texts.url}
          required
          placeholder={texts.urlExample}
          {...CODE}
          {...input("url")}
          onBlur={look}
        />
        {service && (
          <p className="lines">
            <a href={service.keyPage} target="_blank" rel="noreferrer">
              {texts.createKey(service.name)}
            </a>
            {service.name === "GitHub" && <span className="muted">{texts.createKeyHelp}</span>}
          </p>
        )}
        <PasswordInput
          label={texts.key}
          help={linked ? `${texts.keyKept} ${texts.keyHelp}` : texts.keyHelp}
          required={!linked}
          autoComplete="new-password"
          {...input("key")}
          onBlur={look}
          onChange={(key) =>
            setTyped((typed) => ({
              ...typed,
              key,
              // The date of the former key says nothing of a new one.
              key_expires_on:
                !typed.key && typed.key_expires_on === initial.key_expires_on
                  ? ""
                  : typed.key_expires_on,
            }))
          }
        />
        <TextInput
          label={texts.keyExpiry}
          optional
          type="date"
          max="9999-12-31"
          help={texts.keyExpiryHelp}
          {...input("key_expires_on")}
        />
        <TextInput
          label={texts.username}
          optional
          help={texts.usernameHelp}
          {...CODE}
          {...input("username")}
          onBlur={look}
        />
        <BranchChoice
          value={typed.branch}
          onChange={(branch) => setTyped((typed) => ({ ...typed, branch }))}
          known={branches.data}
          error={problemOf(save.error, "branch")}
        />
        {!inPlace && <ErrorNote error={save.error} />}
        <div className="row">
          <Button type="submit" primary busy={save.isPending}>
            {linked ? texts.checkAndSave : texts.checkAndLink}
          </Button>
          <LinkButton to={path(ENVIRONMENTS_PAGE)}>{t.common.cancel}</LinkButton>
        </div>
      </form>
      {unsaved.dialog}
    </section>
  );
}
