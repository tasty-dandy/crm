import { Link } from "react-router";
import type { ContactSummary } from "../../api/types/ContactSummary.ts";
import { useTenant } from "../../core/tenant.ts";
import { Button } from "../../ui/controls.tsx";
import { Avatar } from "../../ui/tiles.tsx";
import { ACCOUNTS } from "../accounts/kind.ts";
import { useAccount } from "../accounts/queries.ts";
import { readOf } from "../records/kind.ts";
import { RecordList } from "../records/RecordList.tsx";
import { CONTACTS, fullName } from "./kind.ts";
import { Mail, Phone } from "./Reach.tsx";

export function ContactList() {
  const { can, path } = useTenant();
  const withAccounts = can(readOf(ACCOUNTS));
  return (
    <RecordList<ContactSummary>
      kind={CONTACTS}
      filters={{ compte: "account_id" }}
      controls={({ value, set }) =>
        value("compte") && <OfAccount id={value("compte")} onClear={() => set("compte", "")} />
      }
      columns={["Contact", ...(withAccounts ? ["Comptes"] : []), "E-mail", "Téléphone"]}
      row={(contact) => {
        const number = contact.mobile ?? contact.phone;
        return (
          <>
            <th scope="row">
              <span className="identity">
                <Avatar name={fullName(contact)} size="medium" />
                <Link to={path(`contacts/${contact.id}`)}>{fullName(contact)}</Link>
              </span>
            </th>
            {withAccounts && (
              <td>
                {contact.accounts.length === 0 ? (
                  <span className="muted">Aucun compte</span>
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
            <td>{contact.email && <Mail address={contact.email} />}</td>
            <td>{number && <Phone number={number} />}</td>
          </>
        );
      }}
      texts={{
        search: "Rechercher un nom, un e-mail, un numéro",
        create: "Nouveau contact",
        archived: "Contacts archivés",
        noneArchived: "Aucun contact archivé",
        seeArchived: "Voir les contacts archivés",
        seeAll: "Revenir aux contacts",
        welcome: "Votre premier contact vous attend",
        welcomeHelp: "Ajoutez une personne pour commencer. Son nom suffit.",
        noMatch: "Aucun contact ne correspond",
        noMatchHelp: "Essayez un autre nom, ou moins de filtres.",
        one: "contact",
        many: "contacts",
      }}
    />
  );
}

/** Only those of an account are shown. */
function OfAccount({ id, onClear }: { id: string; onClear: () => void }) {
  const account = useAccount(id);
  return (
    <span className="row">
      <span>
        Contacts de <strong>{account.data?.name ?? "…"}</strong>
      </span>
      <Button onClick={onClear}>Voir tous les contacts</Button>
    </span>
  );
}
