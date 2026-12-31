import { useQueries } from "@tanstack/react-query";
import { useState } from "react";
import type { ContactDetail } from "../../api/types/ContactDetail.ts";
import type { Event } from "../../api/types/Event.ts";
import { useTenant } from "../../core/tenant.ts";
import { Button, Opener, usePageTitle } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { Avatar, colorOf, LetterTile } from "../../ui/tiles.tsx";
import { ACCOUNTS } from "../accounts/kind.ts";
import { LinkedTables } from "../linked/LinkedRows.tsx";
import { useTablesOf } from "../linked/tables.ts";
import { AddedLines } from "../records/Added.tsx";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { rowOf } from "../records/changes.ts";
import { History } from "../records/History.tsx";
import { propertiesOf, readOf } from "../records/kind.ts";
import { OwnerCard, useMemberNames } from "../records/owner.tsx";
import { recordQuery, useHistory } from "../records/queries.ts";
import {
  RecordActions,
  RecordNotices,
  RecordPage,
  RecordProperties,
  type RecordProps,
  useRecordState,
} from "../records/RecordPage.tsx";
import { describe, ownWords } from "./changes.ts";
import { CONTACTS, fullName, LINKS } from "./kind.ts";
import { AddLink, EditLink, type LinkShown, RemoveLink } from "./LinkDialogs.tsx";
import { Reaches, useNames } from "./Reach.tsx";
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
  const own = ownWords({ member: useMemberNames() });
  const linked = useTablesOf(CONTACTS);
  const words = { schemas, fields: propertiesOf(CONTACTS, schemas), linked, own };
  const typeNames = useNames();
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
      </section>
      <div className="columns">
        <div className="wide stack">
          <Reaches
            contact={contact}
            frozen={state.frozen}
            locked={state.locked}
            schemas={schemas}
          />
          {can(readOf(ACCOUNTS)) && (
            <Accounts
              contact={contact}
              frozen={state.frozen}
              locked={state.locked}
              schemas={schemas}
            />
          )}
          <RecordProperties
            kind={CONTACTS}
            record={contact}
            schemas={schemas}
            frozen={state.frozen}
          />
          <OwnerCard label={CONTACTS.labels.assigned_user_id} id={contact.assigned_user_id} />
          <LinkedTables
            kind={CONTACTS}
            object={CONTACTS.one}
            id={contact.id}
            name={name}
            frozen={state.frozen}
            at={at}
          />
        </div>
        <div className="narrow">
          <History
            kind={CONTACTS}
            id={contact.id}
            at={at}
            describe={(event) => describe(event, words, { account: accountName, ...typeNames })}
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
    const { before, after } = rowOf<{ account_id: string }>(event, LINKS);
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
  schemas,
}: {
  contact: ContactDetail;
  frozen: boolean;
  locked: boolean;
  schemas: ExtendedSchema[];
}) {
  const { path } = useTenant();
  const [open, setOpen] = useState<"add" | { link: LinkShown; removing: boolean } | null>(null);
  const close = () => setOpen(null);
  return (
    <section className="card stack">
      <div className="row apart">
        <h2>{tableName(ACCOUNTS.name)}</h2>
        {!frozen && (
          <Button writes locked={locked} onClick={() => setOpen("add")}>
            {t.contacts.addAccount}
          </Button>
        )}
      </div>
      {contact.accounts.length === 0 ? (
        <p className="muted">{t.contacts.noAccount}</p>
      ) : (
        <ul className="stack tight">
          {contact.accounts.map((account) => (
            <li key={account.account_id} className="row apart opens">
              <span className="identity">
                <LetterTile name={account.name} color={colorOf(account.name)} />
                <span className="lines">
                  <Opener to={path(`comptes/${account.account_id}`)}>{account.name}</Opener>
                  <span className="muted">{account.job_title ?? t.contacts.noJobTitle}</span>
                  <AddedLines target={LINKS} values={account.extended} schemas={schemas} />
                </span>
              </span>
              <span className="row">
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
                          extended: account.extended,
                        },
                        removing,
                      })
                    }
                  />
                )}
                <Icon name="right" />
              </span>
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
      <Button writes aria-label={t.contacts.editLink(of)} locked={locked} onClick={() => open(false)}>
        {t.contacts.changeLink}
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
