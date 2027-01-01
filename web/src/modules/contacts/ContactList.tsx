import { Link } from "react-router";
import type { ContactSummary } from "../../api/types/ContactSummary.ts";
import { useTenant } from "../../core/tenant.ts";
import { Button, Opener } from "../../ui/controls.tsx";
import { Avatar } from "../../ui/tiles.tsx";
import { useAccount } from "../accounts/queries.ts";
import { Owner, OwnerFilter } from "../records/owner.tsx";
import { type Cells, RecordList } from "../records/RecordList.tsx";
import { CONTACTS, fullName } from "./kind.ts";
import { CHANNELS } from "./channels.ts";
import { ReachLink } from "./Reach.tsx";
import { t } from "../../i18n/index.ts";

export function ContactList() {
  const { path } = useTenant();
  const cells: Cells<ContactSummary> = {
    name: (contact) => (
      <th scope="row">
        <span className="identity">
          <Avatar name={fullName(contact)} size="medium" />
          <Opener to={path(`contacts/${contact.id}`)}>{fullName(contact)}</Opener>
        </span>
      </th>
    ),
    accounts: (contact) => (
      <td>
        {contact.accounts.length === 0 ? (
          <span className="muted">{t.contacts.noAccount}</span>
        ) : (
          <span className="lines">
            {contact.accounts.map((account) => (
              <span key={account.account_id}>
                <Link to={path(`comptes/${account.account_id}`)}>{account.name}</Link>
                {account.job_title && <span className="muted">, {account.job_title}</span>}
              </span>
            ))}
          </span>
        )}
      </td>
    ),
    assigned_user_id: (contact) => (
      <td>
        <Owner id={contact.assigned_user_id} />
      </td>
    ),
  };
  for (const channel of CHANNELS) {
    cells[channel.name] = (contact) => (
      <td>
        <span className="lines">
          {contact[channel.name].map(({ id, value }) => (
            <span key={id}>
              <ReachLink channel={channel} value={value} />
            </span>
          ))}
        </span>
      </td>
    );
  }
  return (
    <RecordList<ContactSummary>
      kind={CONTACTS}
      filters={{
        assigned_user_id: {
          name: "responsable",
          control: (tools) => <OwnerFilter kind={CONTACTS} {...tools} />,
        },
        account_id: {
          name: "compte",
          control: ({ value, onChange }) =>
            value && <OfAccount id={value} onClear={() => onChange("")} />,
        },
      }}
      cell={({ key }, contact) => cells[key]?.(contact)}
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
