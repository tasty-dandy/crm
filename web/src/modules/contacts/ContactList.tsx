import { Link } from "react-router";
import type { ContactSummary } from "../../api/types/ContactSummary.ts";
import { useTenant } from "../../core/tenant.ts";
import { Button, Opener } from "../../ui/controls.tsx";
import { Avatar } from "../../ui/tiles.tsx";
import { ACCOUNTS } from "../accounts/kind.ts";
import { useAccount } from "../accounts/queries.ts";
import { readOf } from "../records/kind.ts";
import { Owner, OwnerFilter } from "../records/owner.tsx";
import { RecordList } from "../records/RecordList.tsx";
import { CONTACTS, fullName } from "./kind.ts";
import { CHANNELS } from "./channels.ts";
import { ReachLink } from "./Reach.tsx";
import { t } from "../../i18n/index.ts";
import { columnNames, tableName } from "../../i18n/names.ts";

export function ContactList() {
  const { can, path } = useTenant();
  const withAccounts = can(readOf(ACCOUNTS));
  return (
    <RecordList<ContactSummary>
      kind={CONTACTS}
      filters={{ responsable: "assigned_user_id", compte: "account_id" }}
      controls={({ value, set }) => (
        <>
          <OwnerFilter
            kind={CONTACTS}
            label={CONTACTS.labels.assigned_user_id}
            value={value("responsable")}
            onChange={(id) => set("responsable", id)}
          />
          {value("compte") && (
            <OfAccount id={value("compte")} onClear={() => set("compte", "")} />
          )}
        </>
      )}
      columns={[
        t.contacts.contact,
        ...(withAccounts ? [tableName(ACCOUNTS.name)] : []),
        ...CHANNELS.map(({ name }) => columnNames("contacts", [name])[name]),
        CONTACTS.labels.assigned_user_id,
      ]}
      row={(contact) => (
          <>
            <th scope="row">
              <span className="identity">
                <Avatar name={fullName(contact)} size="medium" />
                <Opener to={path(`contacts/${contact.id}`)}>{fullName(contact)}</Opener>
              </span>
            </th>
            {withAccounts && (
              <td>
                {contact.accounts.length === 0 ? (
                  <span className="muted">{t.contacts.noAccount}</span>
                ) : (
                  <span className="lines">
                    {contact.accounts.map((account) => (
                      <span key={account.account_id}>
                        <Link to={path(`comptes/${account.account_id}`)}>{account.name}</Link>
                        {account.job_title && (
                          <span className="muted">, {account.job_title}</span>
                        )}
                      </span>
                    ))}
                  </span>
                )}
              </td>
            )}
            {CHANNELS.map((channel) => (
              <td key={channel.name}>
                <span className="lines">
                  {contact[channel.name].map(({ id, value }) => (
                    <span key={id}>
                      <ReachLink channel={channel} value={value} />
                    </span>
                  ))}
                </span>
              </td>
            ))}
            <td>
              <Owner id={contact.assigned_user_id} />
            </td>
          </>
      )}
      texts={t.contacts.list}
    />
  );
}

/** Only those of an account are shown. */
function OfAccount({ id, onClear }: { id: string; onClear: () => void }) {
  const account = useAccount(id);
  return (
    <span className="row">
      <span>{t.contacts.ofAccount(<strong>{account.data?.name ?? "…"}</strong>)}</span>
      <Button onClick={onClear}>{t.contacts.seeAll}</Button>
    </span>
  );
}
