import { keepPreviousData, useQuery, useQueryClient } from "@tanstack/react-query";
import { type ReactNode, useDeferredValue, useEffect, useRef, useState } from "react";
import { Navigate, NavLink, useParams } from "react-router";
import type { EmailDraft } from "../api/types/EmailDraft.ts";
import type { EmailKind } from "../api/types/EmailKind.ts";
import type { EmailLookInput } from "../api/types/EmailLookInput.ts";
import type { EmailPreview } from "../api/types/EmailPreview.ts";
import type { EmailTrial } from "../api/types/EmailTrial.ts";
import type { EmailTrialSent } from "../api/types/EmailTrialSent.ts";
import type { EmailVariable } from "../api/types/EmailVariable.ts";
import type { Language } from "../api/types/Language.ts";
import type { TenantEmail } from "../api/types/TenantEmail.ts";
import type { TenantEmails } from "../api/types/TenantEmails.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";
import { languageName } from "../i18n/words.ts";
import {
  BackLink,
  Button,
  Dialog,
  ErrorNote,
  Labeled,
  LoadFailure,
  Loading,
  Opener,
  SaveButton,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../ui/controls.tsx";
import { list } from "../ui/format.ts";
import { Icon } from "../ui/Icon.tsx";
import { useTyping } from "../ui/typing.ts";
import { kept, same, shown } from "./emailTexts.ts";
import { useTenant } from "./tenant.ts";

export const EMAILS_PAGE = "reglages/emails";
const LOOK = "apparence";

/** Names in the addresses, as for the other pages. */
const PAGES: Partial<Record<EmailKind, string>> = {
  invitation: "invitation",
  forgotten_password: "mot-de-passe-oublie",
};

/** Of a logo, in bytes, as the server asks. */
const MAX_LOGO = 200_000;

const keyOf = (tenant: string) => [tenant, "emails"];

function useEmails() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: keyOf(tenant.id),
    queryFn: () => api<TenantEmails>("GET", "/emails"),
    refetchOnWindowFocus: false,
  });
}

function useKeep() {
  const { tenant } = useTenant();
  const queryClient = useQueryClient();
  return (emails: TenantEmails) => queryClient.setQueryData(keyOf(tenant.id), emails);
}

/** The frame of the settings says whom they are for. A copy sends nothing. */
function Loaded({ children }: { children: (emails: TenantEmails) => ReactNode }) {
  const { tenant, production, path } = useTenant();
  if (!tenant.is_admin) return null;
  if (production) return <Navigate to={path("reglages")} replace />;
  return <Content>{children}</Content>;
}

function Content({ children }: { children: (emails: TenantEmails) => ReactNode }) {
  const emails = useEmails();
  if (emails.data) return children(emails.data);
  if (!emails.error) return <Loading />;
  return <LoadFailure error={emails.error} retry={() => void emails.refetch()} />;
}

/** The e-mails of the company, and what it changed in them. */
export function Emails() {
  usePageTitle(t.emails.companyTitle);
  return <Loaded>{(emails) => <List emails={emails} />}</Loaded>;
}

function List({ emails: { sender, languages, messages, look } }: { emails: TenantEmails }) {
  const texts = t.emails;
  const { tenant, path } = useTenant();
  const own = look.logo !== null || look.color !== look.standard_color;
  const stateOf = ({ texts: all }: TenantEmail) => {
    const changed = all.filter(({ own }) => own).map(({ language }) => languageName(language));
    return changed.length
      ? { own: true, label: texts.own(list(changed)) }
      : { own: false, label: texts.standard };
  };
  const row = (to: string, name: string, help: string, state: { own: boolean; label: string }) => (
    <li key={to} className="card row apart opens">
      <span className="lines grow sentence">
        <span className="row">
          <strong>
            <Opener to={path(`${EMAILS_PAGE}/${to}`)}>{name}</Opener>
          </strong>
          <span className={`chip ${state.own ? "primary" : "inactive"}`}>{state.label}</span>
        </span>
        <span className="muted">{help}</span>
      </span>
      <Icon name="right" />
    </li>
  );
  return (
    <>
      <p className="muted">
        {texts.companyIntro(tenant.name)} {sender && texts.sender(sender.name, sender.email)}
      </p>
      {!sender && <p className="banner info">{texts.noSender}</p>}
      <ul className="stack tight">
        {messages.map((email) => {
          const { name, help } = texts.messages[email.message];
          return row(`${PAGES[email.message]}/${languages[0]}`, name, help, stateOf(email));
        })}
        {row(LOOK, texts.look, texts.lookHelp, {
          own,
          label: own ? texts.ownLook : texts.standardLook,
        })}
      </ul>
    </>
  );
}

/** One of the e-mails, in one of the languages of the company. */
export function EmailPage() {
  const { message, language } = useParams();
  return (
    <Loaded>
      {(emails) => {
        const email = emails.messages.find((one) => PAGES[one.message] === message);
        const text = email?.texts.find((one) => one.language === language);
        if (!email || !text) return <ToList />;
        return <Editor key={`${message}/${language}`} emails={emails} email={email} text={text} />;
      }}
    </Loaded>
  );
}

function ToList() {
  const { path } = useTenant();
  return <Navigate to={path(EMAILS_PAGE)} replace />;
}

function Editor({
  emails: { languages, sender },
  email: { message, variables },
  text: { language, standard, own },
}: {
  emails: TenantEmails;
  email: TenantEmail;
  text: TenantEmail["texts"][number];
}) {
  const texts = t.emails;
  const names = texts.variables;
  const title = texts.messages[message].name;
  usePageTitle(title);
  const { api, path } = useTenant();
  const keep = useKeep();
  const saved = own ?? standard;
  const [draft, setDraft] = useState(() => shown(saved, names));
  const [leaving, setLeaving] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const body = useRef<HTMLTextAreaElement>(null);
  const toKeep = kept(draft, names);
  const changed = !same(toKeep, saved);
  const { dialog } = useUnsavedChanges(changed, toSave);
  const address = `/emails/${message}/${language}`;
  const textOf = (emails: TenantEmails) => {
    const email = emails.messages.find((one) => one.message === message);
    const text = email?.texts.find((one) => one.language === language);
    return text?.own ?? standard;
  };
  const { sends, keeps } = useTyping(draft, setDraft);
  const onKept = (emails: TenantEmails) => {
    keep(emails);
    keeps(shown(textOf(emails), names));
  };
  const save = useAction({
    mutationFn: (body: EmailDraft) => {
      sends(draft);
      return api<TenantEmails>("PUT", address, body);
    },
    onSuccess: onKept,
  });
  const back = useAction({
    mutationFn: () => {
      sends(draft);
      return api<TenantEmails>("DELETE", address);
    },
    onSuccess: onKept,
    onDone: () => setLeaving(false),
  });
  const trial = useAction({
    mutationFn: (body: EmailTrial) => api<EmailTrialSent>("POST", "/emails/trial", body),
  });
  const failed = save.error ?? trial.error;
  const change = (part: Partial<EmailDraft>) => {
    setDraft((draft) => ({ ...draft, ...part }));
    if (!save.isPending) save.reset();
    trial.reset();
  };
  const insert = (variable: EmailVariable) => {
    const input = body.current;
    const [start, end] = [input?.selectionStart ?? 0, input?.selectionEnd ?? 0];
    const word = `{${names[variable]}}`;
    change({ body: draft.body.slice(0, start) + word + draft.body.slice(end) });
    // Once the text has changed: typing goes on after the word.
    requestAnimationFrame(() => {
      input?.focus();
      input?.setSelectionRange(start + word.length, start + word.length);
    });
  };
  const inPlace = ["subject", "body", "button"].some((field) => problemOf(failed, field));
  return (
    <>
      {dialog}
      <BackLink to={path(EMAILS_PAGE)}>{texts.companyTitle}</BackLink>
      <h2>{title}</h2>
      {languages.length > 1 && (
        <nav className="tabs" aria-label={t.core.language}>
          {languages.map((one) => (
            <NavLink key={one} to={path(`${EMAILS_PAGE}/${PAGES[message]}/${one}`)}>
              {languageName(one)}
            </NavLink>
          ))}
        </nav>
      )}
      <div className="columns">
        <form
          ref={toSave}
          className="card stack wide"
          onSubmit={(event) => {
            event.preventDefault();
            if (changed) save.mutate(toKeep);
          }}
        >
          <TextInput
            label={texts.subject}
            lang={language}
            required
            value={draft.subject}
            onChange={(subject) => change({ subject })}
            error={problemOf(failed, "subject")}
          />
          <Labeled label={texts.body} help={texts.bodyHelp} error={problemOf(failed, "body")}>
            {(attributes) => (
              <textarea
                {...attributes}
                ref={body}
                lang={language}
                rows={9}
                required
                value={draft.body}
                onChange={(event) => change({ body: event.target.value })}
              />
            )}
          </Labeled>
          <div className="row">
            <span className="muted">{texts.insert}</span>
            {variables.map((variable) => (
              <Button key={variable} onClick={() => insert(variable)}>
                {names[variable]}
              </Button>
            ))}
          </div>
          <TextInput
            label={texts.button}
            lang={language}
            required
            maxLength={60}
            value={draft.button}
            onChange={(button) => change({ button })}
            error={problemOf(failed, "button")}
          />
          <p className="muted">{texts.fixed}</p>
          {!inPlace && <ErrorNote error={failed} />}
          <div className="row">
            <SaveButton changed={changed} busy={save.isPending} />
            {sender && (
              <Button
                busy={trial.isPending}
                onClick={() => trial.mutate({ message, language, draft: toKeep })}
              >
                {texts.trial}
              </Button>
            )}
            {own && <Button onClick={() => setLeaving(true)}>{texts.back}</Button>}
          </div>
          {trial.data && <output className="banner good">{texts.trialSent(trial.data.to)}</output>}
        </form>
        <Preview message={message} language={language} draft={toKeep} />
      </div>
      {leaving && (
        <Dialog title={texts.backTitle} onClose={() => setLeaving(false)}>
          <p>{texts.backHelp(languageName(language))}</p>
          <ErrorNote error={back.error} />
          <div className="row">
            <Button onClick={() => setLeaving(false)}>{t.common.cancel}</Button>
            <Button primary busy={back.isPending} onClick={() => back.mutate()}>
              {texts.back}
            </Button>
          </div>
        </Dialog>
      )}
    </>
  );
}

/** What the server would send: nothing is worked out twice. */
function Preview({
  message,
  language,
  draft,
  color,
  logo,
}: EmailTrial & {
  /** Those being chosen, not saved yet. */
  color?: string;
  logo?: string | null;
}) {
  const texts = t.emails;
  const { tenant, api } = useTenant();
  const typed = useSettled(JSON.stringify({ message, language, draft }));
  const preview = useQuery({
    queryKey: [...keyOf(tenant.id), "preview", typed],
    queryFn: () =>
      api<EmailPreview>("POST", "/emails/preview", JSON.parse(typed) as EmailTrial),
    // The last one that could be written stays, while a part is empty.
    placeholderData: keepPreviousData,
    retry: false,
    gcTime: 0,
  });
  return (
    <section className="stack tight narrow" aria-labelledby="email-preview">
      <h3 id="email-preview">{texts.preview}</h3>
      <p className="muted">{texts.previewHelp}</p>
      {preview.data && (
        <Letter
          letter={{
            ...preview.data,
            ...(color && { color }),
            ...(logo !== undefined && { logo }),
          }}
          language={language}
        />
      )}
    </section>
  );
}

/** The value once nobody has typed for a moment. */
function useSettled(value: string): string {
  const [settled, setSettled] = useState(value);
  useEffect(() => {
    const timer = setTimeout(() => setSettled(value), 300);
    return () => clearTimeout(timer);
  }, [value]);
  return useDeferredValue(settled);
}

function Letter({ letter, language }: { letter: EmailPreview; language: Language }) {
  const { subject, name, logo, paragraphs, button, color, ink, note, footer } = letter;
  return (
    <div className="email-letter" lang={language}>
      <p className="letter-subject">{subject}</p>
      <div className="letter-page">
        {logo ? (
          <img src={logo} alt={name} />
        ) : (
          <p className="letter-name" style={{ color }}>
            {name}
          </p>
        )}
        {paragraphs.map((lines, at) => (
          <p key={at}>{lines.join("\n")}</p>
        ))}
        <p>
          <span
            className="letter-button"
            title={t.emails.link}
            style={{ background: color, color: ink }}
          >
            {button}
          </span>
        </p>
        {note && <p className="muted">{note}</p>}
        <p className="letter-footer muted">{footer}</p>
      </div>
    </div>
  );
}

/** The logo and the color of all the e-mails of the company. */
export function EmailLookPage() {
  usePageTitle(t.emails.look);
  return <Loaded>{(emails) => <LookForm emails={emails} />}</Loaded>;
}

function LookForm({ emails: { look, languages, messages } }: { emails: TenantEmails }) {
  const texts = t.emails;
  const { api, path } = useTenant();
  const keep = useKeep();
  const [color, setColor] = useState(look.color);
  /** A picture that was just chosen, nothing at all, or the one that is kept. */
  const [logo, setLogo] = useState<string | null | undefined>(undefined);
  const [refused, setRefused] = useState<string | null>(null);
  const file = useRef<HTMLInputElement>(null);
  const toSave = useRef<HTMLFormElement>(null);
  const changed = color.trim().toLowerCase() !== look.color || logo !== undefined;
  const { dialog } = useUnsavedChanges(changed, toSave);
  const colors = useTyping(color, setColor);
  const logos = useTyping(logo, setLogo);
  const save = useAction({
    mutationFn: (body: EmailLookInput) => {
      colors.sends(color);
      logos.sends(logo);
      return api<TenantEmails>("PUT", "/emails/look", body);
    },
    onSuccess: (emails) => {
      keep(emails);
      colors.keeps(emails.look.color);
      logos.keeps(undefined);
    },
  });
  const isColor = /^#[0-9a-f]{6}$/i.test(color.trim());
  const shownLogo = logo === undefined ? look.logo : logo;
  const choose = (chosen: File) => {
    if (!save.isPending) save.reset();
    // Not even sent: the server would not say more.
    if (chosen.size > MAX_LOGO) return setRefused(t.reasons.file_too_large({ max: MAX_LOGO }));
    if (!["image/png", "image/jpeg"].includes(chosen.type)) {
      return setRefused(t.reasons.not_a_picture);
    }
    setRefused(null);
    const reader = new FileReader();
    reader.onload = () => setLogo(reader.result as string);
    reader.readAsDataURL(chosen);
  };
  const first = messages[0]?.texts.find((text) => text.language === languages[0]);
  const problem = refused ?? problemOf(save.error, "logo");
  const colorProblem = problemOf(save.error, "color");
  return (
    <>
      {dialog}
      <BackLink to={path(EMAILS_PAGE)}>{texts.companyTitle}</BackLink>
      <h2>{texts.look}</h2>
      <div className="columns">
        <form
          ref={toSave}
          className="card stack wide"
          onSubmit={(event) => {
            event.preventDefault();
            if (!changed) return;
            save.mutate(
              logo === undefined
                ? { logo: "keep", color }
                : logo === null
                  ? { logo: "remove", color }
                  : { logo: "replace", color, content: logo.slice(logo.indexOf(",") + 1) },
            );
          }}
        >
          <div className="field">
            <strong>{texts.logo}</strong>
            {shownLogo && <img className="email-logo" src={shownLogo} alt={texts.logo} />}
            <div className="row">
              <Button onClick={() => file.current?.click()}>{texts.chooseLogo}</Button>
              {shownLogo && (
                <Button
                  onClick={() => {
                    setLogo(look.logo ? null : undefined);
                    setRefused(null);
                  }}
                >
                  {texts.removeLogo}
                </Button>
              )}
              <input
                ref={file}
                type="file"
                hidden
                accept="image/png,image/jpeg"
                aria-label={texts.chooseLogo}
                onChange={({ target }) => {
                  const chosen = target.files?.[0];
                  if (chosen) choose(chosen);
                  // The same one again, once it is corrected.
                  target.value = "";
                }}
              />
            </div>
            {problem ? (
              <span role="alert" className="error">
                {problem}
              </span>
            ) : (
              <span className="help">
                {texts.logoHelp} {!shownLogo && texts.noLogo}
              </span>
            )}
          </div>
          <TextInput
            label={texts.color}
            help={texts.colorHelp}
            required
            autoComplete="off"
            spellCheck={false}
            value={color}
            onChange={(typed) => {
              setColor(typed);
              if (!save.isPending) save.reset();
            }}
            error={colorProblem}
          />
          <div className="row">
            <input
              type="color"
              className="color"
              aria-label={texts.colorPick}
              value={isColor ? color.trim().toLowerCase() : look.color}
              onChange={(event) => {
                setColor(event.target.value);
                if (!save.isPending) save.reset();
              }}
            />
            {color !== look.standard_color && (
              <Button onClick={() => setColor(look.standard_color)}>{texts.standardColor}</Button>
            )}
          </div>
          {!problem && !colorProblem && <ErrorNote error={save.error} />}
          <div className="row">
            <SaveButton changed={changed} busy={save.isPending} />
          </div>
        </form>
        {first && messages[0] && (
          <Preview
            message={messages[0].message}
            language={first.language}
            draft={first.own ?? first.standard}
            color={isColor ? color.trim() : look.color}
            logo={shownLogo}
          />
        )}
      </div>
    </>
  );
}
