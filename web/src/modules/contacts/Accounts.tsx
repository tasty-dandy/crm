import { useState } from "react";
import type { ScreenAction } from "../../api/types/ScreenAction.ts";
import type { LinkUpdate } from "../../api/types/LinkUpdate.ts";
import type { ContactDetail } from "../../api/types/ContactDetail.ts";
import { useBlockTitle } from "../../core/block.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named, tableName } from "../../i18n/names.ts";
import { Button, Opener } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { colorOf, LetterTile } from "../../ui/tiles.tsx";
import { ACCOUNTS } from "../accounts/kind.ts";
import { type RowActions, useRowActions } from "../records/actions.tsx";
import { AddedLines } from "../records/Added.tsx";
import { Badges, UseFor } from "../records/OnlyOne.tsx";
import { SpecializedLines } from "../records/specializations.tsx";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { CONTACTS, fullName, LINKS } from "./kind.ts";
import { AddLink, EditLink, type LinkShown, otherLinks, RemoveLink } from "./LinkDialogs.tsx";

/** What is being done with a link. */
export interface OpenLink {
  action: ScreenAction;
  link: LinkShown;
  removing: boolean;
}

/** The accounts someone works with, and what they do in each. */
export function Accounts({
  contact,
  frozen,
  schemas,
}: {
  contact: ContactDetail;
  frozen: boolean;
  schemas: ExtendedSchema[];
}) {
  const { path, perform } = useTenant();
  const actions = useRowActions(CONTACTS, contact.id, "account");
  const [open, setOpen] = useState<"add" | OpenLink | null>(null);
  const close = () => setOpen(null);
  const title = useBlockTitle(tableName(ACCOUNTS.name));
  return (
    <section className="card stack">
      <div className="row apart">
        <h2>{title}</h2>
        {!frozen && actions.add && (
          <Button writes locked={actions.add.off !== null} onClick={() => setOpen("add")}>
            {named(actions.add.names)}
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
                  <span className="muted">
                    {account.job_title ?? t.contacts.noJobTitle}{" "}
                    <Badges target={LINKS} schemas={schemas} row={account} />
                  </span>
                  <AddedLines target={LINKS} values={account.extended} schemas={schemas} row={account.link_id} />
                  <SpecializedLines all={account.specializations} schemas={schemas} />
                </span>
              </span>
              <span className="row">
                {!frozen && (
                  <UseFor
                    target={LINKS}
                    schemas={schemas}
                    row={account}
                    name={account.name}
                    kind={CONTACTS}
                    edit={actions.edit}
                    save={(action, values) => {
                      const body: LinkUpdate = { job_title: account.job_title, ...values };
                      return perform(action, "PUT", `/contacts/${contact.id}/accounts/${account.account_id}`, body);
                    }}
                  />
                )}
                {!frozen && (
                  <LinkActions
                    of={account.name}
                    actions={actions}
                    open={(action, removing) =>
                      setOpen({
                        action,
                        link: {
                          contactId: contact.id,
                          contactName: fullName(contact),
                          accountId: account.account_id,
                          accountName: account.name,
                          jobTitle: account.job_title,
                          extended: account.extended,
                          specializations: account.specializations,
                          others: otherLinks(contact.accounts, account.account_id),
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
        actions.add && <AddLink action={actions.add} contactId={contact.id} onClose={close} />
      ) : (
        open && <LinkDialog {...open} onClose={close} />
      )}
    </section>
  );
}

export function LinkActions({
  of,
  actions: { edit, remove },
  open,
}: {
  of: string;
  actions: RowActions;
  open: (action: ScreenAction, removing: boolean) => void;
}) {
  return (
    <span className="actions">
      {edit && (
        <Button
          writes
          aria-label={t.contacts.editLink(of)}
          locked={edit.off !== null}
          onClick={() => open(edit, false)}
        >
          {named(edit.names)}
        </Button>
      )}
      {remove && (
        <Button
          aria-label={t.common.removeThis(of)}
          locked={remove.off !== null}
          onClick={() => open(remove, true)}
        >
          {t.common.remove}
        </Button>
      )}
    </span>
  );
}

export function LinkDialog({ removing, ...props }: OpenLink & { onClose: () => void }) {
  return removing ? <RemoveLink {...props} /> : <EditLink {...props} />;
}
