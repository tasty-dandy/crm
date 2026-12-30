import { useState } from "react";
import { Link } from "react-router";
import type { ContactPage } from "../../api/types/ContactPage.ts";
import type { SectionProps } from "../../core/module.ts";
import { useTenant } from "../../core/tenant.ts";
import { Button, LoadFailure, Loading, Opener } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { Avatar } from "../../ui/tiles.tsx";
import { readOf } from "../records/kind.ts";
import { usePause, useRecordLock } from "../records/lock.tsx";
import { useRecords } from "../records/queries.ts";
import { LinkActions, LinkDialog } from "./ContactPage.tsx";
import { CONTACTS, fullName } from "./kind.ts";
import { AddLink, type LinkShown } from "./LinkDialogs.tsx";
import { ReachLines } from "./Reach.tsx";
import { t } from "../../i18n/index.ts";
import { tableName } from "../../i18n/names.ts";

const SHOWN = 10;

/** The people of an account, shown on its page. */
export function AccountContacts(props: SectionProps) {
  const { can } = useTenant();
  return can(readOf(CONTACTS)) ? <Contacts {...props} /> : null;
}

function Contacts({ id, name, frozen }: SectionProps) {
  const { tenant, path } = useTenant();
  const [open, setOpen] = useState<"add" | { link: LinkShown; removing: boolean } | null>(null);
  const query = new URLSearchParams({ account_id: id, limit: String(SHOWN) });
  const contacts = useRecords<ContactPage>(CONTACTS, query.toString());
  const locked = useRecordLock(CONTACTS);
  const paused = usePause();
  const close = () => setOpen(null);
  return (
    <section className="card stack">
      <div className="row apart">
        <h2>{tableName(CONTACTS.name)}</h2>
        {!frozen && (
          <Button writes locked={locked} onClick={() => setOpen("add")}>
            {t.contacts.addContact}
          </Button>
        )}
      </div>
      {!frozen && locked && !paused && (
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
            return (
              <li key={contact.id} className="row apart opens">
                <span className="identity">
                  <Avatar name={contactName} size="medium" />
                  <span className="lines">
                    <Opener to={path(`contacts/${contact.id}`)}>{contactName}</Opener>
                    <span className="muted">{jobTitle ?? t.contacts.noJobTitle}</span>
                    <span className="lines reach">
                      <ReachLines {...contact} />
                    </span>
                  </span>
                </span>
                <span className="row">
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
                  <Icon name="right" />
                </span>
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
