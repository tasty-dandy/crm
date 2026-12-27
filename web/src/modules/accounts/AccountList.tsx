import { Link } from "react-router";
import type { Account } from "../../api/types/Account.ts";
import { useMembers } from "../../core/queries.ts";
import { useTenant } from "../../core/tenant.ts";
import { moment } from "../../ui/format.ts";
import { Avatar, colorOf, LetterTile } from "../../ui/tiles.tsx";
import { RecordList } from "../records/RecordList.tsx";
import { ACCOUNTS, STATUS_OPTIONS, STATUSES } from "./kind.ts";
import { useMemberNames } from "./queries.ts";

export function AccountList() {
  const { path } = useTenant();
  const members = useMembers();
  const memberName = useMemberNames();
  return (
    <RecordList<Account>
      kind={ACCOUNTS}
      filters={{ statut: "status", responsable: "assigned_user_id" }}
      controls={({ value, set }) => (
        <>
          <select
            aria-label="Statut"
            value={value("statut")}
            onChange={(event) => set("statut", event.target.value)}
          >
            <option value="">Tous les statuts</option>
            {STATUS_OPTIONS.map(({ value, label }) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
          <select
            aria-label="Responsable"
            value={value("responsable")}
            onChange={(event) => set("responsable", event.target.value)}
          >
            <option value="">Tous les responsables</option>
            {members.data?.map((member) => (
              <option key={member.id} value={member.id}>
                {member.name}
              </option>
            ))}
          </select>
        </>
      )}
      columns={["Compte", "Statut", "Responsable", "Dernière modification"]}
      row={(account) => {
        const owner = account.assigned_user_id && memberName(account.assigned_user_id);
        return (
          <>
            <th scope="row">
              <span className="identity">
                <LetterTile name={account.name} color={colorOf(account.industry ?? account.name)} />
                <span className="lines">
                  <Link to={path(`comptes/${account.id}`)}>{account.name}</Link>
                  {account.industry && <span className="muted">{account.industry}</span>}
                </span>
              </span>
            </th>
            <td>
              <span className={`chip ${account.status}`}>{STATUSES[account.status]}</span>
            </td>
            <td>
              {owner ? (
                <span className="owner">
                  <Avatar name={owner} />
                  {owner}
                </span>
              ) : (
                "Sans responsable"
              )}
            </td>
            <td className="muted">{moment(account.updated_at)}</td>
          </>
        );
      }}
      texts={{
        search: "Rechercher un nom",
        create: "Nouveau compte",
        archived: "Comptes archivés",
        noneArchived: "Aucun compte archivé",
        seeArchived: "Voir les comptes archivés",
        seeAll: "Revenir aux comptes",
        welcome: "Votre premier client vous attend",
        welcomeHelp: "Ajoutez un compte pour commencer. Quelques informations suffisent.",
        noMatch: "Aucun compte ne correspond",
        noMatchHelp: "Essayez un autre nom, ou moins de filtres.",
        one: "compte",
        many: "comptes",
      }}
    />
  );
}
