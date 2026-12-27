import { useQueries } from "@tanstack/react-query";
import { useState } from "react";
import { Link } from "react-router";
import type { ContactDetail } from "../../api/types/ContactDetail.ts";
import type { Event } from "../../api/types/Event.ts";
import { useTenant } from "../../core/tenant.ts";
import { Button, usePageTitle } from "../../ui/controls.tsx";
import { Avatar, colorOf, LetterTile } from "../../ui/tiles.tsx";
import { ACCOUNTS } from "../accounts/kind.ts";
import { rowOf } from "../records/changes.ts";
import { History } from "../records/History.tsx";
import { propertiesOf, readOf } from "../records/kind.ts";
import { recordQuery, useHistory } from "../records/queries.ts";
import {
  Fact,
  RecordActions,
  RecordNotices,
  RecordPage,
  RecordProperties,
  type RecordProps,
  useRecordState,
} from "../records/RecordPage.tsx";
import { describe } from "./changes.ts";
import { CONTACTS, fullName } from "./kind.ts";
import { AddLink, EditLink, type LinkShown, RemoveLink } from "./LinkDialogs.tsx";
import { Mail, Phone } from "./Reach.tsx";
import { t } from "../../i18n/index.ts";
import { tableName } from "../../i18n/names.ts";

export function ContactPage() {
  return (
    <RecordPage<ContactDetail> kind={CONTACTS}>
      {(props) => <Contact key={props.record.id} {...props} />}
    </RecordPage>
  );
}

function Contact({ record: contact, at, schemas }: RecordProps<ContactDetail>) {
  const name = fullName(contact);
  usePageTitle(name);
  const { can } = useTenant();
  const state = useRecordState(CONTACTS, contact, at);
  const accountName = useAccountNames(contact);
  const words = { schemas, fields: propertiesOf(CONTACTS, schemas) };
  const { labels } = CONTACTS;
  return (
    <>
      <RecordNotices kind={CONTACTS} record={contact} at={at} schemas={schemas} state={state} />
      <section className="card stack">
        <div className="row apart">
          <div className="page-title">
            <Avatar name={name} size="large" />
            <h1>{name}</h1>
          </div>
          <RecordActions kind={CONTACTS} id={contact.id} state={state} />
        </div>
        <dl className="facts">
          <Fact
            icon="mail"
            color="purple"
            label={labels.email}
            value={contact.email && <Mail address={contact.email} />}
          />
          <Fact
            icon="phone"
            color="green"
            label={labels.phone}
            value={contact.phone && <Phone number={contact.phone} />}
          />
          <Fact
            icon="mobile"
            color="teal"
            label={labels.mobile}
            value={contact.mobile && <Phone number={contact.mobile} />}
          />
        </dl>
      </section>
      <div className="columns">
        <div className="wide stack">
          {can(readOf(ACCOUNTS)) && (
            <Accounts contact={contact} frozen={state.frozen} locked={state.locked} />
          )}
          <RecordProperties kind={CONTACTS} record={contact} schemas={schemas} />
        </div>
        <div className="narrow">
          <History
            kind={CONTACTS}
            id={contact.id}
            at={at}
            describe={(event) => describe(event, words, accountName)}
          />
        </div>
      </div>
    </>
  );
}

/** Names of the accounts of a contact, and of those the history is about. */
function useAccountNames(contact: ContactDetail): (id: string) => string {
  const { tenant, api } = useTenant();
  const events: Event[] = useHistory(CONTACTS, contact.id).data?.pages.flat() ?? [];
  const names = new Map(contact.accounts.map(({ account_id, name }) => [account_id, name]));
  const past = events.flatMap((event) => {
    const { before, after } = rowOf<{ account_id: string }>(event, "contacts.links");
    const id = (after ?? before)?.account_id;
    return id && !names.has(id) ? [id] : [];
  });
  const missing = [...new Set(past)];
  const found = useQueries({
    queries: missing.map((id) => recordQuery<{ name: string }>(ACCOUNTS, id, null, { tenant, api })),
  });
  missing.forEach((id, index) => {
    const name = found[index]?.data?.name;
    if (name) names.set(id, name);
  });
  return (id) => names.get(id) ?? "…";
}

/** The accounts someone works with, and what they do in each. */
function Accounts({
  contact,
  frozen,
  locked,
}: {
  contact: ContactDetail;
  frozen: boolean;
  locked: boolean;
}) {
  const { path } = useTenant();
  const [open, setOpen] = useState<"add" | { link: LinkShown; removing: boolean } | null>(null);
  const close = () => setOpen(null);
  return (
    <section className="card stack">
      <div className="row apart">
        <h2>{tableName(ACCOUNTS.name)}</h2>
        {!frozen && (
          <Button locked={locked} onClick={() => setOpen("add")}>
            {t.contacts.addAccount}
          </Button>
        )}
      </div>
      {contact.accounts.length === 0 ? (
        <p className="muted">{t.contacts.noAccount}</p>
      ) : (
        <ul className="stack tight">
          {contact.accounts.map((account) => (
            <li key={account.account_id} className="row apart">
              <span className="identity">
                <LetterTile name={account.name} color={colorOf(account.name)} />
                <span className="lines">
                  <Link to={path(`comptes/${account.account_id}`)}>{account.name}</Link>
                  <span className="muted">{account.job_title ?? t.contacts.noJobTitle}</span>
                </span>
              </span>
              {!frozen && (
                <LinkActions
                  of={account.name}
                  locked={locked}
                  open={(removing) =>
                    setOpen({
                      link: {
                        contactId: contact.id,
                        contactName: fullName(contact),
                        accountId: account.account_id,
                        accountName: account.name,
                        jobTitle: account.job_title,
                      },
                      removing,
                    })
                  }
                />
              )}
            </li>
          ))}
        </ul>
      )}
      {open === "add" ? (
        <AddLink contactId={contact.id} onClose={close} />
      ) : (
        open && <LinkDialog {...open} onClose={close} />
      )}
    </section>
  );
}

export function LinkActions({
  of,
  locked,
  open,
}: {
  of: string;
  locked: boolean;
  open: (removing: boolean) => void;
}) {
  return (
    <span className="actions">
      <Button aria-label={t.contacts.editJobTitle(of)} locked={locked} onClick={() => open(false)}>
        {t.common.edit}
      </Button>
      <Button aria-label={t.common.removeThis(of)} locked={locked} onClick={() => open(true)}>
        {t.common.remove}
      </Button>
    </span>
  );
}

export function LinkDialog({
  link,
  removing,
  onClose,
}: {
  link: LinkShown;
  removing: boolean;
  onClose: () => void;
}) {
  return removing ? (
    <RemoveLink link={link} onClose={onClose} />
  ) : (
    <EditLink link={link} onClose={onClose} />
  );
}
