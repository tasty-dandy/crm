import { useState } from "react";
import { Link } from "react-router";
import type { ContactPage } from "../../api/types/ContactPage.ts";
import type { SuppliedProps } from "../../core/module.ts";
import { useBlockTitle } from "../../core/block.ts";
import { useTenant } from "../../core/tenant.ts";
import { Button, LoadFailure, Loading, Opener } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { Avatar } from "../../ui/tiles.tsx";
import { AddedLines } from "../records/Added.tsx";
import { Badges } from "../records/OnlyOne.tsx";
import { SpecializedLines } from "../records/specializations.tsx";
import { useRowActions } from "../records/actions.tsx";
import { useSchemas } from "../schemas/queries.ts";
import { usePause } from "../records/lock.tsx";
import { useRecords } from "../records/queries.ts";
import { ACCOUNTS } from "../accounts/kind.ts";
import { LinkActions, LinkDialog, type OpenLink } from "./Accounts.tsx";
import { CONTACTS, fullName, LINKS } from "./kind.ts";
import { AddLink, otherLinks } from "./LinkDialogs.tsx";
import { ReachLines } from "./Reach.tsx";
import { t } from "../../i18n/index.ts";
import { named, tableName } from "../../i18n/names.ts";

const SHOWN = 10;

/** The people of an account, shown on its page. */
export function AccountContacts({ id, name, frozen }: SuppliedProps) {
  const { tenant, path } = useTenant();
  const [open, setOpen] = useState<"add" | OpenLink | null>(null);
  const query = new URLSearchParams({ account_id: id, limit: String(SHOWN) });
  const contacts = useRecords<ContactPage>(CONTACTS, query.toString());
  const schemas = useSchemas().data ?? [];
  const actions = useRowActions(ACCOUNTS, id, "contact");
  const { add } = actions;
  const paused = usePause();
  const close = () => setOpen(null);
  const title = useBlockTitle(tableName(CONTACTS.name));
  return (
    <section className="card stack">
      <div className="row apart">
        <h2>{title}</h2>
        {!frozen && add && (
          <Button writes locked={add.off !== null} onClick={() => setOpen("add")}>
            {named(add.names)}
          </Button>
        )}
      </div>
      {!frozen && add?.off && !paused && (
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
            const link = contact.accounts.find(({ account_id }) => account_id === id);
            const jobTitle = link?.job_title ?? null;
            const extended = link?.extended ?? {};
            const specializations = link?.specializations ?? [];
            return (
              <li key={contact.id} className="row apart opens">
                <span className="identity">
                  <Avatar name={contactName} size="medium" />
                  <span className="lines">
                    <Opener to={path(`contacts/${contact.id}`)}>{contactName}</Opener>
                    <span className="muted">
                      {jobTitle ?? t.contacts.noJobTitle}{" "}
                      <Badges target={LINKS} schemas={schemas} row={{ extended, specializations }} />
                    </span>
                    <AddedLines target={LINKS} values={extended} schemas={schemas} />
                    <SpecializedLines all={specializations} schemas={schemas} />
                    <span className="lines reach">
                      <ReachLines {...contact} />
                    </span>
                  </span>
                </span>
                <span className="row">
                  {!frozen && (
                    <LinkActions
                      of={contactName}
                      actions={actions}
                      open={(action, removing) =>
                        setOpen({
                          action,
                          link: {
                            contactId: contact.id,
                            contactName,
                            accountId: id,
                            accountName: name,
                            jobTitle,
                            extended,
                            specializations,
                            others: otherLinks(contact.accounts, id),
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
        add && <AddLink action={add} account={{ id, name }} onClose={close} />
      ) : (
        open && <LinkDialog {...open} onClose={close} />
      )}
    </section>
  );
}
