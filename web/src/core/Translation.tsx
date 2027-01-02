import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useRef, useState } from "react";
import { request } from "../api/client.ts";
import type { TranslationKey } from "../api/types/TranslationKey.ts";
import type { TranslationSettings } from "../api/types/TranslationSettings.ts";
import { useAction } from "../api/useAction.ts";
import { culture, t } from "../i18n/index.ts";
import { problemOf, textOf } from "../i18n/messages.ts";
import {
  Button,
  Dialog,
  ErrorNote,
  LoadFailure,
  Loading,
  PasswordInput,
  usePageTitle,
  useUnsavedChanges,
} from "../ui/controls.tsx";
import { moment } from "../ui/format.ts";
import { IconTile } from "../ui/tiles.tsx";
import { useTyping } from "../ui/typing.ts";

const PATH = "/auth/translation";
const KEY = ["translation-settings"];

/** What proposes names in English. Its key is for all the companies, and is never shown again. */
export function Translation() {
  usePageTitle(t.translation.title);
  const settings = useQuery({
    queryKey: KEY,
    queryFn: () => request<TranslationSettings>("GET", PATH),
    refetchOnWindowFocus: false,
  });
  return (
    <div className="stack">
      <div className="page-title">
        <IconTile icon="pen" color="blue" size="large" />
        <h1>{t.translation.title}</h1>
      </div>
      <p className="muted">
        {t.translation.intro} {t.translation.sent}
      </p>
      {settings.data ? (
        <section className="card stack form">
          <State settings={settings.data} />
          <KeyForm known={settings.data.key_at !== null} />
        </section>
      ) : settings.error ? (
        <LoadFailure error={settings.error} retry={() => void settings.refetch()} />
      ) : (
        <Loading />
      )}
    </div>
  );
}

function State({ settings: { key_at, usage, failure } }: { settings: TranslationSettings }) {
  if (key_at === null) return <output className="banner info">{t.translation.off}</output>;
  const since = t.translation.since(moment(key_at));
  if (failure || !usage) {
    return (
      <output className="banner warm">
        <span>
          <strong>{t.translation.failing}</strong> {failure && textOf(failure)} {since}
        </span>
      </output>
    );
  }
  const full = usage.used >= usage.limit;
  const count = (number: number) => number.toLocaleString(culture);
  return (
    <output className={`banner ${full ? "warm" : "good"}`}>
      <span>
        <strong>{full ? t.translation.full : t.translation.on}</strong>{" "}
        {t.translation.used(count(usage.used), count(usage.limit))} {since}
      </span>
    </output>
  );
}

function KeyForm({ known }: { known: boolean }) {
  const queryClient = useQueryClient();
  const [key, setKey] = useState("");
  const [removing, setRemoving] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const changed = key.trim() !== "";
  const { dialog } = useUnsavedChanges(changed, toSave);
  const { sends, keeps } = useTyping(key, setKey);
  const save = useAction({
    mutationFn: (body: TranslationKey) => {
      sends(key);
      return request<TranslationSettings>("PUT", PATH, { body });
    },
    onSuccess: (kept) => {
      queryClient.setQueryData(KEY, kept);
      keeps("");
    },
  });
  const remove = useAction({
    mutationFn: () => request<void>("DELETE", PATH),
    onSuccess: () => {
      const none: TranslationSettings = { key_at: null, usage: null, failure: null };
      queryClient.setQueryData(KEY, none);
      save.reset();
    },
    onDone: () => setRemoving(false),
  });
  const problem = problemOf(save.error, "key");
  return (
    <form
      ref={toSave}
      className="stack"
      onSubmit={(event) => {
        event.preventDefault();
        if (changed) save.mutate({ key });
      }}
    >
      {dialog}
      <PasswordInput
        label={known ? t.translation.newKey : t.translation.key}
        help={t.translation.keyHelp}
        autoComplete="off"
        spellCheck={false}
        value={key}
        onChange={(typed) => {
          setKey(typed);
          if (save.error) save.reset();
        }}
        error={problem}
      />
      {!problem && <ErrorNote error={save.error} />}
      {save.isSuccess && !changed && (
        <output className="banner good">{t.translation.saved}</output>
      )}
      <div className="row">
        <Button primary type="submit" idle={!changed} busy={save.isPending}>
          {t.translation.save}
        </Button>
        {known && <Button onClick={() => setRemoving(true)}>{t.translation.remove}</Button>}
      </div>
      {removing && (
        <Dialog title={t.translation.removeTitle} onClose={() => setRemoving(false)}>
          <p>{t.translation.removeHelp}</p>
          <ErrorNote error={remove.error} />
          <div className="row">
            <Button danger primary busy={remove.isPending} onClick={() => remove.mutate()}>
              {t.translation.remove}
            </Button>
            <Button onClick={() => setRemoving(false)}>{t.common.cancel}</Button>
          </div>
        </Dialog>
      )}
    </form>
  );
}
