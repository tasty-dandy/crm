import { useState } from "react";
import type { Connection } from "../api/types/Connection.ts";
import type { ConnectionState } from "../api/types/ConnectionState.ts";
import type { KeyInput } from "../api/types/KeyInput.ts";
import type { NewKey as Made } from "../api/types/NewKey.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";
import { READ_FOR_REPORTS } from "../modules/feed/exposure.ts";
import { CopyField } from "../ui/CopyField.tsx";
import {
  Button,
  Dialog,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  LockNote,
  Select,
  TextInput,
  useUnsavedChanges,
} from "../ui/controls.tsx";
import { calendarDate, list, moment } from "../ui/format.ts";
import { Icon } from "../ui/Icon.tsx";
import { AGENTS_ADDRESS, API_ACCESS_PAGE, CONTRACT, isCuttable, type KeyEndChoice, lastDayOf, NEW_KEY_PAGE } from "./apiAccess.ts";
import { useAccessProfiles, useConnections, useGrants, useRefresh, useRefreshAccess } from "./queries.ts";
import { labelsOf, useRights } from "./roles.ts";
import { usePlace } from "./site.ts";
import { useTenant } from "./tenant.ts";

const CREATE_KEY = "api.create_key";
const CONNECT_AGENT = "api.connect_agent";

const LOOKS: Record<ConnectionState, string> = {
  active: "customer",
  suspended: "to-change",
  ended: "inactive",
  cut: "inactive",
};

/** What became of it, and because of whom. */
export function StateChip({
  connection: { state, cut_by, blocked },
}: {
  connection: Pick<Connection, "state" | "cut_by" | "blocked">;
}) {
  if (state === "active" && blocked) {
    return <span className="chip to-change">{t.connections.blocked}</span>;
  }
  const chip = <span className={`chip ${LOOKS[state]}`}>{t.access.states[state]}</span>;
  if (!cut_by) return chip;
  return (
    <>
      {chip} <small className="muted">{t.connections.cutBy(cut_by)}</small>
    </>
  );
}

/** The programs that work for the person, whatever became of them. */
export function Connections() {
  const texts = t.access;
  const { can, path } = useTenant();
  const { general } = usePlace().site;
  const connections = useConnections();
  const [cutting, setCutting] = useState<Connection | null>(null);
  if (connections.error && !connections.data) {
    return <LoadFailure error={connections.error} retry={() => void connections.refetch()} />;
  }
  if (!connections.data) return <Loading />;
  const all = connections.data;
  return (
    <>
      <div className="row apart">
        <h2>{texts.connections}</h2>
        {can(CREATE_KEY) && (
          <LinkButton writes to={path(NEW_KEY_PAGE)}>
            <Icon name="plus" /> {texts.newKey}
          </LinkButton>
        )}
      </div>
      {all.some(({ kind, state }) => kind === "key" && state === "suspended") && (
        <p className="banner alert">{texts.suspended}</p>
      )}
      {all.some(({ kind, state }) => kind === "agent" && state === "suspended") && (
        <p className="banner alert">{t.agents.suspended}</p>
      )}
      {all.length ? (
        <div className="card table-card">
          <div className="scroll">
            <Table connections={all} cut={setCutting} />
          </div>
        </div>
      ) : (
        <div className="card">
          <strong>{texts.noConnection}</strong>
          <p className="muted">{texts.noConnectionHelp}</p>
        </div>
      )}
      {can(CONNECT_AGENT) && general && (
        <CopyField label={t.agents.address} value={general + AGENTS_ADDRESS} />
      )}
      {can(CREATE_KEY) && (
        <p className="muted">
          {texts.forDevelopers}{" "}
          <a href={CONTRACT} target="_blank" rel="noreferrer">
            {texts.documentation}
          </a>
        </p>
      )}
      {cutting && <Cutting connection={cutting} onClose={() => setCutting(null)} />}
    </>
  );
}

function Table({
  connections,
  cut,
}: {
  connections: Connection[];
  cut: (connection: Connection) => void;
}) {
  const texts = t.access;
  return (
    <table aria-label={texts.connections}>
      <thead>
        <tr>
          <th scope="col">{t.common.name}</th>
          <th scope="col">{texts.kind}</th>
          <th scope="col">{texts.profile}</th>
          <th scope="col">{texts.end}</th>
          <th scope="col">{texts.lastCall}</th>
          <th scope="col">{texts.state}</th>
          <th scope="col">
            <span className="visually-hidden">{texts.cut}</span>
          </th>
        </tr>
      </thead>
      <tbody>
        {connections.map((one) => (
          <tr key={one.id}>
            <th scope="row">
              <strong>{one.name}</strong>
            </th>
            <td data-label={texts.kind}>{texts.kinds[one.kind]}</td>
            <td data-label={texts.profile}>{one.access_profile ?? "–"}</td>
            <td data-label={texts.end}>
              {one.last_day ? calendarDate(one.last_day) : texts.endless}
            </td>
            <td data-label={texts.lastCall}>
              {one.last_used_at ? moment(one.last_used_at) : texts.never}
            </td>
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

export function Cutting({
  connection,
  owner,
  onClose,
}: {
  connection: Connection;
  /** Name of the person, when it is not for them that it is cut off. */
  owner?: string;
  onClose: () => void;
}) {
  const texts = t.access;
  const { api } = useTenant();
  const refresh = useRefresh();
  const cut = useAction({
    mutationFn: () => api<void>("DELETE", `/connections/${connection.id}`),
    onSuccess: refresh,
    onDone: onClose,
  });
  const help = connection.kind === "agent" ? t.agents.cutHelp : texts.cutHelp;
  return (
    <Dialog title={texts.cutTitle(connection.name)} onClose={onClose}>
      <p>{owner ? t.connections.cutHelp(owner) : help}</p>
      <ErrorNote error={cut.error} />
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button danger primary busy={cut.isPending} onClick={() => cut.mutate()}>
          {texts.cut}
        </Button>
      </div>
    </Dialog>
  );
}

const ENDS: KeyEndChoice[] = ["days", "year", "date", "never"];

export function NewKey() {
  const texts = t.access;
  const { api, can, path, tenant } = useTenant();
  const refresh = useRefreshAccess();
  const access = useAccessProfiles();
  const rights = useRights(useGrants().data ?? []);
  const [name, setName] = useState("");
  const [profile, setProfile] = useState("");
  const [end, setEnd] = useState<KeyEndChoice>("year");
  const [date, setDate] = useState("");
  const [key, setKey] = useState<string | null>(null);
  const changed = Boolean(name || profile || date) || end !== "year";
  // Shown once: nobody leaves it by mistake.
  const unsaved = useUnsavedChanges(
    key !== null || changed,
    null,
    key === null
      ? {}
      : { loses: texts.leavingKey, stay: texts.stay },
  );
  const create = useAction({
    mutationFn: (body: KeyInput) => api<Made>("POST", "/connections", body),
    onSuccess: (made) => {
      setKey(made.key);
      void refresh();
    },
  });
  if (!can(CREATE_KEY) && key === null) {
    return (
      <LockNote title={t.failures.forbidden}>
        {t.common.askAccess(texts.toOpen, tenant.name)}
      </LockNote>
    );
  }
  if (key !== null) {
    return (
      <section className="card stack">
        <h2>{texts.ready}</h2>
        <p className="banner warm">{texts.copyNow}</p>
        <CopyField label={texts.key} value={key} />
        <div className="row">
          <Button
            primary
            onClick={() => {
              unsaved.release();
              unsaved.leave(path(API_ACCESS_PAGE), { replace: true });
            }}
          >
            {texts.copiedKey}
          </Button>
        </div>
        {unsaved.dialog}
      </section>
    );
  }
  if (!access.data) {
    if (!access.error) return <Loading />;
    return <LoadFailure error={access.error} retry={() => void access.refetch()} />;
  }
  const { profiles } = access.data;
  if (!profiles.length) {
    return (
      <div className="card centered">
        <h2>{texts.profileFirst}</h2>
        <p className="muted">{texts.profileFirstHelp}</p>
        <LinkButton primary writes to={path(`${API_ACCESS_PAGE}/nouveau?cle`)}>
          <Icon name="plus" /> {texts.create}
        </LinkButton>
      </div>
    );
  }
  const chosen = profiles.find(({ id }) => id === profile) ?? profiles[0]!;
  const forReports = chosen.permissions.includes(READ_FOR_REPORTS);
  // The reports only have the records that the person sees.
  const partly = labelsOf(
    chosen.permissions.filter((one) => one in tenant.owners_seen),
    rights,
  );
  const lastDay = lastDayOf(end, date, tenant.timezone);
  const problems = {
    name: problemOf(create.error, "name"),
    access_profile_id: problemOf(create.error, "access_profile_id"),
    end: problemOf(create.error, "end"),
  };
  const until = lastDay && end !== "date" ? texts.until(calendarDate(lastDay)) : undefined;
  return (
    <section className="card stack edit">
      <h2>{texts.newKey}</h2>
      <form
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (create.isPending) return;
          create.mutate({
            name,
            access_profile_id: chosen.id,
            end: lastDay === null ? "never" : { last_day: lastDay },
          });
        }}
      >
        <TextInput
          label={t.common.name}
          help={texts.keyName}
          required
          autoComplete="off"
          placeholder={texts.keyExample}
          value={name}
          onChange={setName}
          error={problems.name}
        />
        <Select
          label={texts.profile}
          value={chosen.id}
          onChange={setProfile}
          options={profiles.map((one) => ({ value: one.id, label: one.name }))}
          error={problems.access_profile_id}
        />
        <Select
          label={texts.end}
          help={end === "never" ? texts.endlessHelp : until}
          value={end}
          onChange={(value) => setEnd(value as KeyEndChoice)}
          options={ENDS.map((one) => ({ value: one, label: texts.ends[one] }))}
          error={end === "date" ? null : problems.end}
        />
        {end === "date" && (
          <TextInput
            label={texts.lastDay}
            type="date"
            max="9999-12-31"
            required
            value={date}
            onChange={setDate}
            error={problems.end}
          />
        )}
        {forReports && (
          <output className="banner info">
            <div>
              {t.feed.aYear}
              {partly.length > 0 && <p>{t.feed.onlyYours(list(partly))}</p>}
            </div>
          </output>
        )}
        {!Object.values(problems).some(Boolean) && <ErrorNote error={create.error} />}
        <div className="row">
          <Button type="submit" primary writes busy={create.isPending}>
            {texts.createKey}
          </Button>
          <LinkButton to={path(API_ACCESS_PAGE)}>{t.common.cancel}</LinkButton>
        </div>
      </form>
      {unsaved.dialog}
    </section>
  );
}
