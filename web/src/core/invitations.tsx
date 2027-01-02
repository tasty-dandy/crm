import { useRef, useState } from "react";
import type { Sending } from "../api/types/Sending.ts";
import { t } from "../i18n/index.ts";
import { textOf } from "../i18n/messages.ts";
import { Button, ErrorNote } from "../ui/controls.tsx";
import { dayOf } from "../ui/format.ts";

interface Invited {
  email: string;
  expires_at: string;
  sending: Sending | null;
}

/** Between two looks at e-mails about to leave, then at those that are tried again. */
const SOON = 2_000;
const LATER = 15_000;

/** When to look again at what becomes of the e-mails, if some have not left yet. */
export function lookAgain(invitations: Invited[] | undefined): number | false {
  const waiting = invitations?.filter(({ sending }) => sending?.state === "waiting") ?? [];
  if (!waiting.length) return false;
  return waiting.some(({ sending }) => !sending?.failure) ? SOON : LATER;
}

/** One line of a list of people: they have not accepted yet. */
export function PendingInvitation({
  invitation: { email, expires_at, sending },
  profile,
  cancel,
  renew,
  sends,
}: {
  invitation: Invited;
  profile?: string | undefined;
  cancel: { mutate: () => void; isPending: boolean; error: Error | null };
  /** Makes another link, that leaves by e-mail or not. */
  renew: { mutate: (byEmail: boolean) => void; isPending: boolean; error: Error | null };
  /** Whether the CRM sends e-mails here. */
  sends: boolean;
}) {
  const texts = t.members;
  const until = dayOf(expires_at);
  const failed = sending && sending.state !== "sent" && sending.failure;
  const waiting =
    sending?.state === "sent"
      ? texts.sent(until)
      : sending?.state === "waiting" && !failed
        ? texts.sending
        : texts.waiting(until);
  return (
    <li className="card stack tight">
      <div className="row apart">
        <span className="identity row">
          <span aria-hidden="true" className="tile round ink medium">
            @
          </span>
          <span className="lines grow">
            <strong>{email}</strong>
            <span className="muted">{profile ? `${profile} · ${waiting}` : waiting}</span>
          </span>
        </span>
        <span className="row">
          {sends && (
            <Button
              aria-label={texts.resendLabel(email)}
              busy={renew.isPending}
              onClick={() => renew.mutate(true)}
            >
              {texts.resend}
            </Button>
          )}
          {(sends || sending) && (
            <Button
              aria-label={texts.byHandLabel(email)}
              busy={renew.isPending}
              onClick={() => renew.mutate(false)}
            >
              {texts.byHand}
            </Button>
          )}
          <Button
            aria-label={texts.cancelLabel(email)}
            busy={cancel.isPending}
            onClick={() => cancel.mutate()}
          >
            {texts.cancel}
          </Button>
        </span>
      </div>
      {failed && (
        <p className="banner warm">
          <span>
            <strong>{texts.notSent}</strong> {textOf(failed)}{" "}
            {sending.state === "waiting" && texts.retrying}
          </span>
        </p>
      )}
      {sends && <p className="muted">{texts.renewHelp}</p>}
      <ErrorNote error={cancel.error ?? renew.error} />
    </li>
  );
}

/** Shown once: whoever invites hands over the link themselves. */
export function InvitationLink({
  email,
  token,
  onClose,
}: {
  email: string;
  token: string;
  onClose: () => void;
}) {
  const texts = t.members;
  const link = `${window.location.origin}/invitation#${token}`;
  const input = useRef<HTMLInputElement>(null);
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(link);
      setCopied(true);
    } catch {
      // Not allowed by the browser: ready to be copied by hand.
      input.current?.select();
    }
  };
  return (
    <section className="card stack tight">
      <h2>{texts.sendLink(email)}</h2>
      <div className="field">
        <input ref={input} aria-label={texts.link} readOnly value={link} />
      </div>
      <p className="muted">{texts.linkHelp}</p>
      <div className="row">
        <Button primary onClick={() => void copy()}>
          {texts.copy}
        </Button>
        <Button onClick={onClose}>{t.common.close}</Button>
        <output className="muted">{copied && texts.copied}</output>
      </div>
    </section>
  );
}
