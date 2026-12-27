import { useState } from "react";
import { Link } from "react-router";
import type { ContactPage } from "../../api/types/ContactPage.ts";
import type { SectionProps } from "../../core/module.ts";
import { useTenant } from "../../core/tenant.ts";
import { Button, LoadFailure, Loading } from "../../ui/controls.tsx";
import { Avatar } from "../../ui/tiles.tsx";
import { readOf, writeOf } from "../records/kind.ts";
import { useRecords } from "../records/queries.ts";
import { LinkActions, LinkDialog } from "./ContactPage.tsx";
import { CONTACTS, fullName } from "./kind.ts";
import { AddLink, type LinkShown } from "./LinkDialogs.tsx";
import { Mail, Phone } from "./Reach.tsx";
import { t } from "../../i18n/index.ts";
import { tableName } from "../../i18n/names.ts";

const SHOWN = 10;

/** The people of an account, shown on its page. */
export function AccountContacts(props: SectionProps) {
  const { can } = useTenant();
  return can(readOf(CONTACTS)) ? <Contacts {...props} /> : null;
}

function Contacts({ id, name, frozen }: SectionProps) {
  const { tenant, can, path } = useTenant();
  const [open, setOpen] = useState<"add" | { link: LinkShown; removing: boolean } | null>(null);
  const query = new URLSearchParams({ account_id: id, limit: String(SHOWN) });
  const contacts = useRecords<ContactPage>(CONTACTS, query.toString());
  const locked = !can(writeOf(CONTACTS));
  const close = () => setOpen(null);
  return (
    <section className="card stack">
      <div className="row apart">
        <h2>{tableName(CONTACTS.name)}</h2>
        {!frozen && (
          <Button locked={locked} onClick={() => setOpen("add")}>
            {t.contacts.addContact}
          </Button>
        )}
      </div>
      {!frozen && locked && (
        <p className="muted">{t.common.askAccess(CONTACTS.texts.toEdit, tenant.name)}</p>
      )}
      {contacts.error ? (
        <LoadFailure error={contacts.error} retry={() => void contacts.refetch()} />
      ) : !contacts.data ? (
        <Loading />
      ) : contacts.data.total === 0 ? (
        <p className="muted">{t.contacts.noContact}</p>
      ) : (
        <ul className="stack tight">
          {contacts.data.items.map((contact) => {
            const contactName = fullName(contact);
            const jobTitle =
              contact.accounts.find(({ account_id }) => account_id === id)?.job_title ?? null;
            const numbers = [contact.mobile, contact.phone].filter((number) => number !== null);
            return (
              <li key={contact.id} className="row apart">
                <span className="identity">
                  <Avatar name={contactName} size="medium" />
                  <span className="lines">
                    <Link to={path(`contacts/${contact.id}`)}>{contactName}</Link>
                    <span className="muted">{jobTitle ?? t.contacts.noJobTitle}</span>
                    <span className="lines reach">
                      {contact.email && <Mail address={contact.email} />}
                      {numbers.map((number) => (
                        <Phone key={number} number={number} />
                      ))}
                    </span>
                  </span>
                </span>
                {!frozen && (
                  <LinkActions
                    of={contactName}
                    locked={locked}
                    open={(removing) =>
                      setOpen({
                        link: {
                          contactId: contact.id,
                          contactName,
                          accountId: id,
                          accountName: name,
                          jobTitle,
                        },
                        removing,
                      })
                    }
                  />
                )}
              </li>
            );
          })}
        </ul>
      )}
      {contacts.data && contacts.data.total > SHOWN && (
        <Link to={path(`contacts?compte=${id}`)}>{t.contacts.seeThese(contacts.data.total)}</Link>
      )}
      {open === "add" ? (
        <AddLink account={{ id, name }} onClose={close} />
      ) : (
        open && <LinkDialog {...open} onClose={close} />
      )}
    </section>
  );
}
