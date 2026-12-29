import { Link } from "react-router";
import type { Account } from "../../api/types/Account.ts";
import { useMembers } from "../../core/queries.ts";
import { useTenant } from "../../core/tenant.ts";
import { moment } from "../../ui/format.ts";
import { Avatar, colorOf, LetterTile } from "../../ui/tiles.tsx";
import { RecordList } from "../records/RecordList.tsx";
import { useIndustries, useIndustryNames } from "./industries.ts";
import { valueOptions } from "../schemas/valueTree.ts";
import { ACCOUNTS, statusOptions } from "./kind.ts";
import { useMemberNames } from "./queries.ts";
import { t } from "../../i18n/index.ts";

export function AccountList() {
  const { path } = useTenant();
  const members = useMembers();
  const industries = useIndustries();
  const industryName = useIndustryNames().short;
  const memberName = useMemberNames();
  const { labels } = ACCOUNTS;
  return (
    <RecordList<Account>
      kind={ACCOUNTS}
      filters={{ statut: "status", responsable: "assigned_user_id", secteur: "industry_id" }}
      controls={({ value, set }) => (
        <>
          <select
            aria-label={labels.status}
            value={value("statut")}
            onChange={(event) => set("statut", event.target.value)}
          >
            <option value="">{t.accounts.allStatuses}</option>
            {statusOptions().map(({ value, label }) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
          <select
            aria-label={labels.assigned_user_id}
            value={value("responsable")}
            onChange={(event) => set("responsable", event.target.value)}
          >
            <option value="">{t.accounts.allOwners}</option>
            {members.data?.map((member) => (
              <option key={member.id} value={member.id}>
                {member.name}
              </option>
            ))}
          </select>
          <select
            aria-label={labels.industry_id}
            value={value("secteur")}
            onChange={(event) => set("secteur", event.target.value)}
          >
            <option value="">{t.accounts.allIndustries}</option>
            {valueOptions(industries.data ?? [], value("secteur")).map(({ value, label }) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
        </>
      )}
      columns={[
        t.accounts.account,
        labels.status,
        labels.assigned_user_id,
        t.accounts.lastChange,
      ]}
      row={(account) => {
        const owner = account.assigned_user_id && memberName(account.assigned_user_id);
        return (
          <>
            <th scope="row">
              <span className="identity">
                <LetterTile name={account.name} color={colorOf(account.industry_id ?? account.name)} />
                <span className="lines">
                  <Link to={path(`comptes/${account.id}`)}>{account.name}</Link>
                  {account.industry_id && (
                    <span className="muted">{industryName(account.industry_id)}</span>
                  )}
                </span>
              </span>
            </th>
            <td>
              <span className={`chip ${account.status}`}>{t.accounts.statuses[account.status]}</span>
            </td>
            <td>
              {owner ? (
                <span className="owner">
                  <Avatar name={owner} />
                  {owner}
                </span>
              ) : (
                t.accounts.noOwner
              )}
            </td>
            <td className="muted">{moment(account.updated_at)}</td>
          </>
        );
      }}
      texts={t.accounts.list}
    />
  );
}
