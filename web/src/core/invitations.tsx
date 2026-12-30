import { useRef, useState } from "react";
import { t } from "../i18n/index.ts";
import { Button, ErrorNote } from "../ui/controls.tsx";
import { dayOf } from "../ui/format.ts";

/** One line of a list of people: they have not accepted yet. */
export function PendingInvitation({
  invitation: { email, expires_at },
  profile,
  cancel,
}: {
  invitation: { email: string; expires_at: string };
  profile?: string | undefined;
  cancel: { mutate: () => void; isPending: boolean; error: Error | null };
}) {
  const texts = t.members;
  const waiting = texts.waiting(dayOf(expires_at));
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
        <Button
          aria-label={texts.cancelLabel(email)}
          busy={cancel.isPending}
          onClick={() => cancel.mutate()}
        >
          {texts.cancel}
        </Button>
      </div>
      <ErrorNote error={cancel.error} />
    </li>
  );
}

/** Shown once: whoever invites sends the link themselves. */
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
