import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useRef, useState } from "react";
import { request } from "../api/client.ts";
import type { BackupPlanInput } from "../api/types/BackupPlanInput.ts";
import type { BackupSettings } from "../api/types/BackupSettings.ts";
import type { BackupStorage } from "../api/types/BackupStorage.ts";
import type { BackupStorageInput } from "../api/types/BackupStorageInput.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { problemOf, textOf } from "../i18n/messages.ts";
import {
  Button,
  Dialog,
  ErrorNote,
  LoadFailure,
  Loading,
  PasswordInput,
  SaveButton,
  Select,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../ui/controls.tsx";
import { moment, size } from "../ui/format.ts";
import { IconTile } from "../ui/tiles.tsx";
import { useStartAgain, useTyping } from "../ui/typing.ts";

const PATH = "/auth/backups";
const STORAGE = `${PATH}/storage`;
const KEY = ["nightly-backups"];
/** Something may go wrong, or right again, while the page is open. */
const SOMETIMES = 60_000;
const DAYS = [7, 14, 30, 60, 90, 180, 365];
const HOURS = Array.from({ length: 24 }, (_, hour) => hour);

/** The backups of all the companies, and where they are kept. */
export function NightlyBackups() {
  const texts = t.backups;
  usePageTitle(texts.title);
  const settings = useQuery({
    queryKey: KEY,
    queryFn: () => request<BackupSettings>("GET", PATH),
    refetchInterval: SOMETIMES,
  });
  return (
    <div className="stack">
      <div className="page-title">
        <IconTile icon="box" color="teal" size="large" />
        <h1>{texts.title}</h1>
      </div>
      <p className="muted">{texts.intro}</p>
      {settings.data ? (
        <>
          <State settings={settings.data} />
          <Plan settings={settings.data} />
          <Second settings={settings.data} />
          <p className="banner info">
            <span>
              <strong>{texts.keepKeyTitle}</strong> {texts.keepKey}
            </span>
          </p>
        </>
      ) : settings.error ? (
        <LoadFailure error={settings.error} retry={() => void settings.refetch()} />
      ) : (
        <Loading />
      )}
    </div>
  );
}

function State({ settings: { last, failed, storage } }: { settings: BackupSettings }) {
  const texts = t.backups;
  const night = last && texts.last(moment(last.made_at), last.companies, size(last.bytes));
  if (failed.length === 0) {
    return last && storage?.failure ? (
      <output className="banner warm">
        <span>
          <strong>{texts.onlyHere}</strong> {night}
        </span>
      </output>
    ) : last ? (
      <output className="banner good">
        <span>
          <strong>{texts.allGood}</strong> {night}
        </span>
      </output>
    ) : (
      <output className="banner info">{texts.none}</output>
    );
  }
  return (
    <>
      {failed.map(({ company, failure, last_at }) => (
        <output key={company} className="banner grave">
          <span>
            <strong>{company === null ? texts.failedSystem : texts.failed(company)}</strong>{" "}
            {texts.failures[failure]} {texts.retry}{" "}
            {last_at ? texts.lastBackup(moment(last_at)) : texts.neverSaved}
          </span>
        </output>
      ))}
      {night && <p className="muted">{night}</p>}
    </>
  );
}

function useKeep() {
  const queryClient = useQueryClient();
  return (settings: BackupSettings) => queryClient.setQueryData(KEY, settings);
}

/** Two digits, as on a clock. */
const clock = (hour: number) => `${String(hour).padStart(2, "0")}:00`;

function Plan({ settings }: { settings: BackupSettings }) {
  const texts = t.backups;
  const keep = useKeep();
  const [typed, setTyped] = useState<Partial<Pick<BackupSettings, "hour" | "days">>>({});
  const toSave = useRef<HTMLFormElement>(null);
  const { hour, days } = { ...settings, ...typed };
  const changed = hour !== settings.hour || days !== settings.days;
  const { dialog } = useUnsavedChanges(changed, toSave);
  const { sends, keeps } = useTyping(typed, setTyped);
  const save = useAction({
    mutationFn: (body: BackupPlanInput) => {
      sends(typed);
      return request<BackupSettings>("PUT", PATH, { body });
    },
    onSuccess: (saved) => {
      keep(saved);
      keeps({});
    },
  });
  // An hour is that of whoever chooses it.
  const here = Intl.DateTimeFormat().resolvedOptions().timeZone;
  const timezone = hour === settings.hour ? settings.timezone : here;
  const offered = DAYS.includes(settings.days) ? DAYS : [settings.days, ...DAYS];
  return (
    <form
      ref={toSave}
      className="card stack form"
      onSubmit={(event) => {
        event.preventDefault();
        if (changed) save.mutate({ hour, days, timezone });
      }}
    >
      {dialog}
      <h2>{texts.plan}</h2>
      <Select
        label={texts.hour}
        help={texts.hourHelp(timezone)}
        value={String(hour)}
        onChange={(value) => setTyped({ ...typed, hour: Number(value) })}
        options={HOURS.map((hour) => ({ value: String(hour), label: clock(hour) }))}
      />
      <Select
        label={texts.keep}
        help={texts.daysHelp}
        value={String(days)}
        onChange={(value) => setTyped({ ...typed, days: Number(value) })}
        options={offered.map((days) => ({ value: String(days), label: texts.days(days) }))}
      />
      <ErrorNote error={save.error} />
      <div className="row">
        <SaveButton changed={changed} busy={save.isPending} />
      </div>
    </form>
  );
}

function Second({ settings: { storage, last } }: { settings: BackupSettings }) {
  const texts = t.backups;
  return (
    <section className="card stack form">
      <h2>{texts.second}</h2>
      {!storage ? (
        <output className="banner warm">
          <span>
            <strong>{texts.noSecondTitle}</strong> {texts.noSecond}
          </span>
        </output>
      ) : storage.failure ? (
        <output className="banner grave">
          <span>
            <strong>{texts.silentTitle}</strong> {textOf(storage.failure)} {texts.silent}
          </span>
        </output>
      ) : storage.waiting > 0 ? (
        <output className="banner info">{texts.waiting(storage.waiting)}</output>
      ) : (
        <output className="banner good">{last ? texts.secondGood : texts.tried}</output>
      )}
      <StorageForm known={storage} />
    </section>
  );
}

const typedOf = (known: BackupStorage | null) => ({
  address: known?.address ?? "",
  bucket: known?.bucket ?? "",
  region: known?.region ?? "",
  key_id: known?.key_id ?? "",
  secret: "",
});

function StorageForm({ known }: { known: BackupStorage | null }) {
  const texts = t.backups;
  const keep = useKeep();
  const saved = typedOf(known);
  const [typed, setTyped] = useState(saved);
  const [removing, setRemoving] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const fields = Object.keys(saved) as (keyof typeof saved)[];
  const changed = fields.some((field) => typed[field].trim() !== saved[field]);
  const { dialog } = useUnsavedChanges(changed, toSave);
  const { sends, keeps } = useTyping(typed, setTyped);
  useStartAgain(known === null, () => setTyped(saved));
  const save = useAction({
    mutationFn: (body: BackupStorageInput) => {
      sends(typed);
      return request<BackupSettings>("PUT", STORAGE, { body });
    },
    onSuccess: (settings) => {
      keep(settings);
      keeps(typedOf(settings.storage));
    },
  });
  const input = (field: keyof typeof saved) => ({
    value: typed[field],
    onChange: (value: string) => {
      setTyped((typed) => ({ ...typed, [field]: value }));
      if (save.error) save.reset();
    },
    error: problemOf(save.error, field),
    autoComplete: "off",
    spellCheck: false,
  });
  const inPlace = fields.some((field) => problemOf(save.error, field));
  return (
    <form
      ref={toSave}
      className="stack"
      onSubmit={(event) => {
        event.preventDefault();
        save.mutate({ ...typed, secret: typed.secret.trim() || null });
      }}
    >
      {dialog}
      <TextInput
        {...input("address")}
        label={texts.address}
        help={texts.addressHelp}
        type="url"
        required
      />
      <TextInput
        {...input("bucket")}
        label={texts.bucket}
        help={texts.bucketHelp}
        autoCapitalize="none"
        required
      />
      <TextInput {...input("region")} label={texts.region} autoCapitalize="none" required />
      <TextInput {...input("key_id")} label={texts.keyId} autoCapitalize="none" required />
      <PasswordInput
        {...input("secret")}
        label={known ? texts.newSecret : texts.secret}
        help={known ? texts.secretKept : undefined}
        required={!known}
      />
      <p className="muted">{texts.tryHelp}</p>
      {inPlace ? <p className="muted">{texts.nothingSaved}</p> : <ErrorNote error={save.error} />}
      {save.isSuccess && !changed && <output className="muted">{texts.tried}</output>}
      <div className="row">
        <Button primary type="submit" busy={save.isPending}>
          {texts.save}
        </Button>
        {known && <Button onClick={() => setRemoving(true)}>{texts.remove}</Button>}
      </div>
      {removing && <Removal onClose={() => setRemoving(false)} />}
    </form>
  );
}

function Removal({ onClose }: { onClose: () => void }) {
  const texts = t.backups;
  const queryClient = useQueryClient();
  const remove = useAction({
    mutationFn: () => request<void>("DELETE", STORAGE),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: KEY }),
    onDone: onClose,
  });
  return (
    <Dialog title={texts.removeTitle} onClose={onClose}>
      <p>{texts.removeHelp}</p>
      <ErrorNote error={remove.error} />
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button danger primary busy={remove.isPending} onClick={() => remove.mutate()}>
          {texts.remove}
        </Button>
      </div>
    </Dialog>
  );
}
