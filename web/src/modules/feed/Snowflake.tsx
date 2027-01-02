/** The same data, sent each night to the Snowflake account of the company. */
import { useRef, useState } from "react";
import type { Snowflake as Shown } from "../../api/types/Snowflake.ts";
import type { SnowflakeInput } from "../../api/types/SnowflakeInput.ts";
import type { SnowflakeLink } from "../../api/types/SnowflakeLink.ts";
import { useAction } from "../../api/useAction.ts";
import { useRefresh } from "../../core/queries.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { problemOf, textOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import type { Reason } from "../../i18n/words.ts";
import { CopyField } from "../../ui/CopyField.tsx";
import {
  Button,
  Dialog,
  ErrorNote,
  LoadFailure,
  Loading,
  SaveButton,
  Select,
  TextInput,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { moment } from "../../ui/format.ts";
import { useTyped } from "../../ui/typing.ts";
import { SNOWFLAKE, useSnowflake } from "./queries.ts";

const HOURS = Array.from({ length: 24 }, (_, hour) => hour);

/** Two digits, as on a clock. */
const clock = (hour: number) => `${String(hour).padStart(2, "0")}:00`;

/** Names that nobody has to choose. */
const START = {
  account: "",
  username: "CRM_SENDER",
  role: "CRM_SENDER",
  warehouse: "CRM_SENDER",
  database: "CRM",
  schema: "DATA",
  hour: 3,
};
const NAMES = ["username", "role", "warehouse", "database", "schema"] as const;

const typedOf = (link: SnowflakeLink | null) =>
  link ? { ...link.place, hour: link.hour } : START;

export function Snowflake() {
  const texts = t.feed.snowflake;
  const shown = useSnowflake();
  return (
    <section className="card stack" aria-labelledby="snowflake">
      <h2 id="snowflake">{texts.title}</h2>
      <p className="muted">{texts.intro}</p>
      {shown.data ? (
        <Settings shown={shown.data} />
      ) : shown.error ? (
        <LoadFailure error={shown.error} retry={() => void shown.refetch()} />
      ) : (
        <Loading />
      )}
    </section>
  );
}

function Settings({ shown }: { shown: Shown }) {
  const off = shown.save.off as Reason | null;
  if (off && !shown.link) return <p className="banner plain">{textOf(off)}</p>;
  return (
    <>
      {shown.link && <State link={shown.link} />}
      <Place shown={shown} />
      {shown.link && <Access shown={shown} link={shown.link} />}
    </>
  );
}

function State({ link: { ready, sending, sent, failure, hour } }: { link: SnowflakeLink }) {
  const texts = t.feed.snowflake;
  const last = sent && texts.sent(moment(sent.at), sent.tables, sent.rows);
  if (!ready) {
    return (
      <output className="banner warm">
        <span>
          <strong>{texts.toDo}</strong> {texts.toDoHelp}
        </span>
      </output>
    );
  }
  if (sending) return <output className="banner info">{texts.sending}</output>;
  if (failure) {
    return (
      <output className="banner grave">
        <span>
          <strong>{texts.failed(moment(failure.at))}</strong> {textOf(failure.why)} {texts.retry}{" "}
          {last}
        </span>
      </output>
    );
  }
  return (
    <output className="banner good">
      <span>
        <strong>{texts.ready}</strong> {last ?? texts.waiting(clock(hour))}
      </span>
    </output>
  );
}

function Place({ shown: { link, save: action } }: { shown: Shown }) {
  const texts = t.feed.snowflake;
  const { perform } = useTenant();
  const refresh = useRefresh();
  const saved = typedOf(link);
  const { draft, setTyped, sends, keeps } = useTyped(saved);
  const toSave = useRef<HTMLFormElement>(null);
  const changed = (Object.keys(START) as (keyof typeof START)[]).some(
    (field) => draft[field] !== saved[field],
  );
  const { dialog } = useUnsavedChanges(changed, toSave);
  // An hour is that of whoever chooses it.
  const here = Intl.DateTimeFormat().resolvedOptions().timeZone;
  const timezone = link && draft.hour === link.hour ? link.timezone : here;
  const save = useAction({
    mutationFn: () => {
      sends(draft);
      const { hour, ...place } = draft;
      const input: SnowflakeInput = { place, hour, timezone };
      return perform<void>(action, "PUT", SNOWFLAKE, input);
    },
    onSuccess: async () => {
      await refresh();
      keeps();
    },
  });
  const input = (field: Exclude<keyof typeof START, "hour">) => ({
    label: texts[field],
    value: draft[field],
    onChange: (value: string) => {
      setTyped({ ...draft, [field]: value });
      if (save.error) save.reset();
    },
    error: problemOf(save.error, field),
    autoComplete: "off",
    autoCapitalize: "none",
    spellCheck: false,
    required: true,
  });
  const inPlace = ["account", ...NAMES].some((field) => problemOf(save.error, field));
  return (
    <form
      ref={toSave}
      className="stack form"
      onSubmit={(event) => {
        event.preventDefault();
        if (changed) save.mutate();
      }}
    >
      {dialog}
      <TextInput {...input("account")} help={texts.accountHelp} />
      <Select
        label={texts.hour}
        help={texts.hourHelp(timezone)}
        value={String(draft.hour)}
        onChange={(hour) => setTyped({ ...draft, hour: Number(hour) })}
        options={HOURS.map((hour) => ({ value: String(hour), label: clock(hour) }))}
      />
      <details open={NAMES.some((field) => problemOf(save.error, field)) || undefined}>
        <summary>{texts.names}</summary>
        <div className="stack">
          {NAMES.map((field) => (
            <TextInput key={field} {...input(field)} />
          ))}
        </div>
      </details>
      <p className="muted">{texts.seenByAll}</p>
      {!inPlace && <ErrorNote error={save.error} />}
      <div className="row">
        <SaveButton changed={changed} busy={save.isPending} locked={action.off !== null} />
      </div>
    </form>
  );
}

function Access({ shown, link }: { shown: Shown; link: SnowflakeLink }) {
  const texts = t.feed.snowflake;
  const { perform } = useTenant();
  const refresh = useRefresh();
  const [stopping, setStopping] = useState(false);
  const attempt = useAction({
    mutationFn: () => perform<void>(shown.try_it, "POST", `${SNOWFLAKE}/try`),
    onSuccess: refresh,
  });
  const send = useAction({
    mutationFn: () => perform<void>(shown.send, "POST", `${SNOWFLAKE}/send`),
    onSuccess: refresh,
  });
  const script = (
    <>
      <CopyField label={texts.script} value={link.script} rows={8} />
      <p className="muted">{texts.scriptHelp(link.place.role)}</p>
    </>
  );
  return (
    <div className="stack">
      {link.ready ? (
        <details>
          <summary>{texts.script}</summary>
          {script}
        </details>
      ) : (
        script
      )}
      <ErrorNote error={attempt.error ?? send.error} />
      {attempt.isSuccess && link.ready && <output className="muted">{texts.tried}</output>}
      <div className="row">
        <Button
          primary={!link.ready}
          writes
          busy={attempt.isPending}
          locked={shown.try_it.off !== null}
          onClick={() => attempt.mutate()}
        >
          {named(shown.try_it.names)}
        </Button>
        {link.ready && (
          <Button
            writes
            busy={send.isPending || link.sending}
            locked={shown.send.off !== null}
            onClick={() => send.mutate()}
          >
            {named(shown.send.names)}
          </Button>
        )}
        <Button locked={shown.unlink.off !== null} onClick={() => setStopping(true)}>
          {named(shown.unlink.names)}
        </Button>
      </div>
      {stopping && <Stopping shown={shown} onClose={() => setStopping(false)} />}
    </div>
  );
}

function Stopping({ shown, onClose }: { shown: Shown; onClose: () => void }) {
  const texts = t.feed.snowflake;
  const { perform } = useTenant();
  const refresh = useRefresh();
  const stop = useAction({
    mutationFn: () => perform<void>(shown.unlink, "DELETE", SNOWFLAKE),
    onSuccess: refresh,
    onDone: onClose,
  });
  return (
    <Dialog title={texts.stopping} onClose={onClose}>
      <p>{texts.stoppingHelp}</p>
      <ErrorNote error={stop.error} />
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button danger primary writes busy={stop.isPending} onClick={() => stop.mutate()}>
          {named(shown.unlink.names)}
        </Button>
      </div>
    </Dialog>
  );
}
