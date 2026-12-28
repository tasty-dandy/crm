import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useNavigate, useParams } from "react-router";
import { request } from "../api/client.ts";
import type { DatabaseServer } from "../api/types/DatabaseServer.ts";
import type { ServerContent } from "../api/types/ServerContent.ts";
import type { ServerInput } from "../api/types/ServerInput.ts";
import type { ServerLogin } from "../api/types/ServerLogin.ts";
import type { ServerTest } from "../api/types/ServerTest.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { messageOf, problemOf } from "../i18n/messages.ts";
import {
  BackLink,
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
import { Icon } from "../ui/Icon.tsx";
import { SERVERS_PAGE, serverQuery, serversQuery } from "./servers.ts";

const POSTGRESQL_PORT = "5432";

export function NewServer() {
  usePageTitle(t.servers.add);
  return (
    <div className="stack edit">
      <BackLink to={SERVERS_PAGE}>{t.servers.back}</BackLink>
      <h1>{t.servers.add}</h1>
      <ServerForm known={null} />
    </div>
  );
}

export function EditServer() {
  const id = useParams()["id"]!;
  const content = useQuery({ ...serverQuery(id), refetchOnWindowFocus: false });
  const known = content.data?.server;
  const title = t.common.editing(known?.name ?? "…");
  usePageTitle(title);
  if (known) {
    return (
      <div className="stack edit">
        <BackLink to={`${SERVERS_PAGE}/${id}`}>{known.name}</BackLink>
        <h1>{title}</h1>
        <ServerForm key={id} known={known} />
      </div>
    );
  }
  return content.error ? (
    <LoadFailure error={content.error} retry={() => void content.refetch()} />
  ) : (
    <Loading />
  );
}

/** Zero if it is not a whole number: the server then says what it expects. */
const whole = (typed: string) => (/^\d{1,9}$/.test(typed.trim()) ? Number(typed) : 0);

function ServerForm({ known }: { known: DatabaseServer | null }) {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const saved = {
    name: known?.name ?? "",
    host: known?.host ?? "",
    port: String(known?.port ?? POSTGRESQL_PORT),
    username: known?.username ?? "",
    password: "",
    space: String(known?.space_gb ?? ""),
  };
  const [typed, setTyped] = useState(saved);
  // The CRM is there already: nothing tells it how to enter.
  const entered = known !== null && known.host === null;
  const { name, host, port, username, password, space } = typed;
  const moved = host !== saved.host || port !== saved.port || username !== saved.username;
  const newLogin = !entered && (known === null || moved || password !== "");
  const login: ServerLogin | null = newLogin ? { host, port: whole(port), username, password } : null;

  const test = useAction({
    mutationFn: (login: ServerLogin | null) =>
      login
        ? request<ServerTest>("POST", "/auth/servers/test", { body: login })
        : request<ServerTest>("POST", `/auth/servers/${known!.id}/test`),
  });
  // The outcome is about what was tested, not about what was typed since.
  const current = JSON.stringify(test.variables) === JSON.stringify(login);
  const passed = current && test.isSuccess;
  const changed = JSON.stringify(typed) !== JSON.stringify(saved);

  const save = useAction({
    mutationFn: (body: ServerInput) =>
      known
        ? request<ServerContent>("PUT", `/auth/servers/${known.id}`, { body })
        : request<ServerContent>("POST", "/auth/servers", { body }),
    onSuccess: (content) => {
      queryClient.setQueryData(serverQuery(content.server.id).queryKey, content);
      void queryClient.invalidateQueries({ queryKey: serversQuery.queryKey, exact: true });
    },
    onDone: ({ server }) => {
      release();
      void navigate(known ? `${SERVERS_PAGE}/${server.id}` : SERVERS_PAGE);
    },
  });
  const { dialog, release } = useUnsavedChanges(changed);
  const ready = changed && (!newLogin || passed);

  const failure = current ? test.error : null;
  const problem = (field: string) => problemOf(failure, field) ?? problemOf(save.error, field);
  const input = (field: keyof typeof typed) => ({
    value: typed[field],
    onChange: (value: string) => setTyped((typed) => ({ ...typed, [field]: value })),
    error: problem(field === "space" ? "space_gb" : field),
  });
  const code = { autoCapitalize: "none", autoComplete: "off", spellCheck: false };
  const inPlace = (error: unknown) =>
    ["name", "host", "port", "username", "password", "space_gb"].some((f) => problemOf(error, f));
  return (
    <form
      className="card stack"
      onSubmit={(event) => {
        event.preventDefault();
        if (ready) save.mutate({ name, space_gb: whole(space), login });
      }}
    >
      {dialog}
      <TextInput label={t.servers.name} help={t.servers.nameHelp} {...input("name")} />
      {!entered && (
        <>
          <div className="address-row">
            <div className="grow">
              <TextInput label={t.servers.host} {...code} {...input("host")} />
            </div>
            <div className="port">
              <TextInput label={t.servers.port} inputMode="numeric" {...code} {...input("port")} />
            </div>
          </div>
          <TextInput label={t.servers.user} {...code} {...input("username")} />
          <PasswordInput
            label={t.servers.password}
            autoComplete="new-password"
            help={
              known ? (moved ? t.servers.passwordAgain : t.servers.passwordKept) : undefined
            }
            {...input("password")}
          />
        </>
      )}
      <TextInput
        label={t.servers.space}
        help={t.servers.spaceHelp}
        inputMode="numeric"
        {...input("space")}
      />
      {!entered && (
        <>
          <div className="row">
            <Button busy={test.isPending} onClick={() => test.mutate(login)}>
              {t.servers.test}
            </Button>
          </div>
          {passed && <Works found={test.data!} />}
          {failure && !inPlace(failure) && (
            <div role="alert" className="banner warm">
              <div className="lines">
                <strong>{t.servers.fails}</strong>
                <span>{messageOf(failure)}</span>
              </div>
            </div>
          )}
        </>
      )}
      {!inPlace(save.error) && <ErrorNote error={save.error} />}
      <div className="row">
        <Button type="submit" primary busy={save.isPending} idle={!ready}>
          {known ? t.common.save : t.servers.addThis}
        </Button>
        <LinkButton to={known ? `${SERVERS_PAGE}/${known.id}` : SERVERS_PAGE}>
          {t.common.cancel}
        </LinkButton>
      </div>
      {newLogin && !passed && <p className="help">{t.servers.testFirst}</p>}
    </form>
  );
}

function Works({ found: { version, encrypted } }: { found: ServerTest }) {
  const checks = [
    encrypted ? t.servers.encrypted : t.servers.local,
    t.servers.version(version),
    t.servers.creates,
  ];
  return (
    <output className="banner good">
      <span className="lines">
        <strong>{t.servers.works}</strong>
        <span className="lines checks">
          {checks.map((check) => (
            <span key={check}>
              <Icon name="check" />
              {check}
            </span>
          ))}
        </span>
      </span>
    </output>
  );
}
