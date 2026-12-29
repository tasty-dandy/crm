import { useState } from "react";
import type { GitRepository } from "../api/types/GitRepository.ts";
import type { GitRepositoryInput } from "../api/types/GitRepositoryInput.ts";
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
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../ui/controls.tsx";
import { moment } from "../ui/format.ts";
import { useEnvironments, useRefresh } from "./queries.ts";
import { useTenant } from "./tenant.ts";

export const ENVIRONMENTS_PAGE = "reglages/environnements";
const REPOSITORY_PAGE = `${ENVIRONMENTS_PAGE}/depot`;

/** Where the tenant works, and the git repository that keeps its settings. */
export function EnvironmentsPage() {
  const texts = t.environments;
  usePageTitle(texts.title);
  const { tenant } = useTenant();
  const environments = useEnvironments();
  // The frame of the settings says whom they are for.
  if (!tenant.is_admin) return null;
  if (environments.error) {
    return <LoadFailure error={environments.error} retry={() => void environments.refetch()} />;
  }
  if (!environments.data) return <Loading />;
  const { connection, version, repository } = environments.data;
  return (
    <>
      <section className="card row apart">
        <span className="lines grow">
          <strong>{texts.production}</strong>
          <span className="muted">{texts.productionHelp(connection)}</span>
        </span>
        {version ? (
          <span className="lines">
            <strong>{texts.version(version.number, version.name ?? texts.firstVersion)}</strong>
            <span className="muted">
              {version.sent ? moment(version.created_at) : texts.waiting}
            </span>
          </span>
        ) : (
          <span className="muted">{texts.noVersion}</span>
        )}
      </section>
      {repository ? <Repository repository={repository} /> : <Missing />}
    </>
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
  const { url, checked_at, problem } = repository;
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
      <div className="row apart">
        <span className="lines grow sentence">
          <span>{url.replace(/^https:\/\//, "").replace(/\.git$/, "")}</span>
          <span className="muted">{texts.checkedOn(moment(checked_at))}</span>
        </span>
        <span className="row">
          <Button writes busy={check.isPending} onClick={() => check.mutate()}>
            {texts.check}
          </Button>
          <LinkButton writes primary={Boolean(problem)} to={path(REPOSITORY_PAGE)}>
            {t.common.edit}
          </LinkButton>
        </span>
      </div>
      <ErrorNote error={check.error} />
    </section>
  );
}

export function RepositoryPage() {
  const { tenant } = useTenant();
  const environments = useEnvironments();
  usePageTitle(t.environments.repository);
  if (!tenant.is_admin) return null;
  if (environments.data) return <Form repository={environments.data.repository} />;
  return environments.error ? (
    <LoadFailure error={environments.error} retry={() => void environments.refetch()} />
  ) : (
    <Loading />
  );
}

const CODE = { autoCapitalize: "none", autoComplete: "off", spellCheck: false };

function Form({ repository }: { repository: GitRepository | null }) {
  const texts = t.environments;
  const { api, path } = useTenant();
  const refresh = useRefresh();
  // As it was when the form was opened.
  const [linked] = useState(repository !== null);
  const [initial] = useState({
    url: repository?.url ?? "",
    username: repository?.username ?? "",
    key: "",
  });
  const [typed, setTyped] = useState(initial);
  const unsaved = useUnsavedChanges(JSON.stringify(typed) !== JSON.stringify(initial));
  const save = useAction({
    mutationFn: (body: GitRepositoryInput) =>
      api<GitRepository>("PUT", "/environments/repository", body),
    onSuccess: () => {
      unsaved.release();
      return refresh();
    },
    onDone: () => unsaved.leave(path(ENVIRONMENTS_PAGE), { replace: true }),
  });
  const input = (field: keyof typeof typed) => ({
    value: typed[field],
    onChange: (value: string) => setTyped((typed) => ({ ...typed, [field]: value })),
    error: problemOf(save.error, field),
  });
  const inPlace = Object.keys(typed).some((field) => problemOf(save.error, field));
  return (
    <section className="card stack edit">
      <h2>{linked ? texts.editing : texts.link}</h2>
      <p className="muted">{texts.formHelp}</p>
      <form
        className="stack"
        onSubmit={(event) => {
          event.preventDefault();
          save.mutate({ ...typed, key: typed.key || null });
        }}
      >
        <TextInput
          label={texts.url}
          required
          placeholder={texts.urlExample}
          {...CODE}
          {...input("url")}
        />
        <PasswordInput
          label={texts.key}
          help={linked ? `${texts.keyKept} ${texts.keyHelp}` : texts.keyHelp}
          required={!linked}
          autoComplete="new-password"
          {...input("key")}
        />
        <TextInput
          label={texts.username}
          optional
          help={texts.usernameHelp}
          {...CODE}
          {...input("username")}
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
