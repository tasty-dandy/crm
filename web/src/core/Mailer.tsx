import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useRef, useState } from "react";
import { request } from "../api/client.ts";
import type { LinkedMailer } from "../api/types/LinkedMailer.ts";
import type { MailerInput } from "../api/types/MailerInput.ts";
import type { MailerSettings } from "../api/types/MailerSettings.ts";
import type { TrialInput } from "../api/types/TrialInput.ts";
import type { UnsentEmail } from "../api/types/UnsentEmail.ts";
import { useAction } from "../api/useAction.ts";
import { culture, languageOf, t } from "../i18n/index.ts";
import { problemOf, textOf } from "../i18n/messages.ts";
import {
  Button,
  Dialog,
  ErrorNote,
  LoadFailure,
  Loading,
  PasswordInput,
  SaveButton,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../ui/controls.tsx";
import { moment } from "../ui/format.ts";
import { IconTile } from "../ui/tiles.tsx";
import { useStartAgain, useTyping } from "../ui/typing.ts";
import { profileQuery } from "./queries.ts";
import { usePlace } from "./site.ts";

const PATH = "/auth/mailer";
const KEY = ["mailer-settings"];
/** While something waits to be sent again. */
const SOMETIMES = 15_000;

/** What sends the e-mails of all the companies. Its key is never shown again. */
export function Mailer() {
  const texts = t.emails;
  usePageTitle(texts.title);
  const settings = useQuery({
    queryKey: KEY,
    queryFn: () => request<MailerSettings>("GET", PATH),
    refetchOnWindowFocus: false,
    refetchInterval: ({ state: { data } }) => (data?.unsent.length ? SOMETIMES : false),
  });
  return (
    <div className="stack">
      <div className="page-title">
        <IconTile icon="mail" color="purple" size="large" />
        <h1>{texts.title}</h1>
      </div>
      <p className="muted">{texts.intro}</p>
      {settings.data ? (
        <Content settings={settings.data} />
      ) : settings.error ? (
        <LoadFailure error={settings.error} retry={() => void settings.refetch()} />
      ) : (
        <Loading />
      )}
    </div>
  );
}

function Content({ settings: { mailer, has_address, unsent } }: { settings: MailerSettings }) {
  const texts = t.emails;
  if (!has_address && !mailer) return <p className="banner warm">{texts.noAddress}</p>;
  return (
    <>
      {unsent.length > 0 && <Unsent emails={unsent} />}
      <section className="card stack form">
        {mailer ? (
          <output className="banner good">
            <span>
              <strong>{texts.on}</strong>{" "}
              {mailer.tried_at && texts.tried(moment(mailer.tried_at))}
            </span>
          </output>
        ) : (
          <output className="banner info">{texts.off}</output>
        )}
        <MailerForm known={mailer} />
      </section>
    </>
  );
}

function useKeep() {
  const queryClient = useQueryClient();
  const { update } = usePlace();
  return (settings: MailerSettings) => {
    queryClient.setQueryData(KEY, settings);
    update({ sends_emails: settings.mailer !== null && settings.has_address });
  };
}

const typedOf = (known: LinkedMailer | null) => ({
  address: known?.address ?? "",
  api_user: known?.api_user ?? "",
  sender_name: known?.sender_name ?? "CRM",
  sender_email: known?.sender_email ?? "",
  key: "",
});

function MailerForm({ known }: { known: LinkedMailer | null }) {
  const texts = t.emails;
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
    mutationFn: (body: MailerInput) => {
      sends(typed);
      return request<MailerSettings>("PUT", PATH, { body });
    },
    onSuccess: (settings) => {
      keep(settings);
      keeps(typedOf(settings.mailer));
    },
  });
  const input = (field: keyof typeof saved) => ({
    value: typed[field],
    onChange: (value: string) => {
      setTyped((typed) => ({ ...typed, [field]: value }));
      if (save.error) save.reset();
    },
    error: problemOf(save.error, field),
  });
  const inPlace = fields.some((field) => problemOf(save.error, field));
  return (
    <form
      ref={toSave}
      className="stack"
      onSubmit={(event) => {
        event.preventDefault();
        if (changed) save.mutate({ ...typed, key: typed.key.trim() || null });
      }}
    >
      {dialog}
      <TextInput
        {...input("address")}
        label={texts.address}
        help={texts.addressHelp}
        type="url"
        autoComplete="off"
        spellCheck={false}
        required
      />
      <TextInput
        {...input("api_user")}
        label={texts.apiUser}
        autoComplete="off"
        autoCapitalize="none"
        spellCheck={false}
        required
      />
      <PasswordInput
        {...input("key")}
        label={known ? texts.newKey : texts.key}
        help={known ? texts.keyKept : texts.keyHelp}
        autoComplete="off"
        spellCheck={false}
        required={!known}
      />
      <TextInput {...input("sender_name")} label={texts.senderName} autoComplete="off" required />
      <TextInput
        {...input("sender_email")}
        label={texts.senderEmail}
        help={texts.senderEmailHelp}
        type="email"
        autoComplete="off"
        required
      />
      {inPlace ? (
        <p className="muted">{texts.nothingSaved}</p>
      ) : (
        <ErrorNote error={save.error} />
      )}
      <div className="row">
        <SaveButton changed={changed} busy={save.isPending} />
        {known && <Trial idle={changed} />}
        {known && <Button onClick={() => setRemoving(true)}>{texts.remove}</Button>}
      </div>
      {removing && <Removal onClose={() => setRemoving(false)} />}
    </form>
  );
}

/** With what is saved: what is being typed is tried when it is saved. */
function Trial({ idle }: { idle: boolean }) {
  const texts = t.emails;
  const keep = useKeep();
  const profile = useQuery(profileQuery);
  const trial = useAction({
    mutationFn: (body: TrialInput) => request<MailerSettings>("POST", `${PATH}/trial`, { body }),
    onSuccess: keep,
  });
  return (
    <>
      <Button
        idle={idle}
        busy={trial.isPending}
        onClick={() => trial.mutate({ language: languageOf(culture) })}
      >
        {texts.tryIt}
      </Button>
      <ErrorNote error={trial.error} />
      {trial.isSuccess && profile.data && (
        <output className="muted">{texts.triedTo(profile.data.user.email)}</output>
      )}
    </>
  );
}

function Removal({ onClose }: { onClose: () => void }) {
  const texts = t.emails;
  const queryClient = useQueryClient();
  const { update } = usePlace();
  const remove = useAction({
    mutationFn: () => request<void>("DELETE", PATH),
    onSuccess: async () => {
      update({ sends_emails: false });
      await queryClient.invalidateQueries({ queryKey: KEY });
    },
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

function Unsent({ emails }: { emails: UnsentEmail[] }) {
  const texts = t.emails;
  const [open, setOpen] = useState(false);
  const keep = useKeep();
  const retry = useAction({
    mutationFn: () => request<MailerSettings>("POST", `${PATH}/unsent/retry`),
    onSuccess: keep,
  });
  const state = ({ waiting, useful }: UnsentEmail) =>
    !useful ? texts.tooLate : waiting ? texts.retrying : texts.givenUp;
  return (
    <section className="stack tight">
      <div className="banner warm">
        <span>
          <strong>{texts.unsent(emails.length)}</strong> {texts.retryingAlone}
        </span>
        <Button aria-expanded={open} onClick={() => setOpen(!open)}>
          {open ? t.common.hide : texts.seeThem}
        </Button>
      </div>
      {open && (
        <div className="card stack">
          <h2>{texts.unsentTitle}</h2>
          <ul className="stack tight">
            {emails.map((email) => (
              <li key={email.id} className="lines">
                <strong>{email.recipient}</strong>
                <span className="muted">
                  {[
                    texts.messages[email.message].name,
                    email.company ?? texts.forWhom,
                    moment(email.created_at),
                    state(email),
                  ].join(" · ")}
                </span>
                <span>{textOf(email.failure)}</span>
              </li>
            ))}
          </ul>
          {emails.some(({ useful }) => useful) && (
            <div className="row">
              <Button primary busy={retry.isPending} onClick={() => retry.mutate()}>
                {texts.retryAll}
              </Button>
            </div>
          )}
          <ErrorNote error={retry.error} />
        </div>
      )}
    </section>
  );
}
