import { useState } from "react";
import type { ContactDetail } from "../../api/types/ContactDetail.ts";
import { useBlockTitle } from "../../core/block.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { tableName } from "../../i18n/names.ts";
import { Button, Opener } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { colorOf, LetterTile } from "../../ui/tiles.tsx";
import { ACCOUNTS } from "../accounts/kind.ts";
import { AddedLines } from "../records/Added.tsx";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { fullName, LINKS } from "./kind.ts";
import { AddLink, EditLink, type LinkShown, RemoveLink } from "./LinkDialogs.tsx";

/** The accounts someone works with, and what they do in each. */
export function Accounts({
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
  const title = useBlockTitle(tableName(ACCOUNTS.name));
  return (
    <section className="card stack">
      <div className="row apart">
        <h2>{title}</h2>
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
