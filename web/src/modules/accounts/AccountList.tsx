import type { Account } from "../../api/types/Account.ts";
import { useTenant } from "../../core/tenant.ts";
import { Opener } from "../../ui/controls.tsx";
import { moment } from "../../ui/format.ts";
import { colorOf, LetterTile } from "../../ui/tiles.tsx";
import { Owner, OwnerFilter } from "../records/owner.tsx";
import { RecordList } from "../records/RecordList.tsx";
import { useIndustries, useIndustryNames } from "./industries.ts";
import { keyOptions } from "../schemas/valueTree.ts";
import { ACCOUNTS, statusOptions } from "./kind.ts";
import { t } from "../../i18n/index.ts";

export function AccountList() {
  const { path } = useTenant();
  const industries = useIndustries();
  const industryName = useIndustryNames().short;
  const { labels } = ACCOUNTS;
  return (
    <RecordList<Account>
      kind={ACCOUNTS}
      filters={{ statut: "status", responsable: "assigned_user_id", secteur: "industry" }}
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
          <OwnerFilter
            kind={ACCOUNTS}
            label={labels.assigned_user_id}
            value={value("responsable")}
            onChange={(id) => set("responsable", id)}
          />
          <select
            aria-label={labels.industry}
            value={value("secteur")}
            onChange={(event) => set("secteur", event.target.value)}
          >
            <option value="">{t.accounts.allIndustries}</option>
            {keyOptions(industries.data ?? [], value("secteur")).map(({ value, label }) => (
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
      row={(account) => (
          <>
            <th scope="row">
              <span className="identity">
                <LetterTile name={account.name} color={colorOf(account.industry ?? account.name)} />
                <span className="lines">
                  <Opener to={path(`comptes/${account.id}`)}>{account.name}</Opener>
                  {account.industry && (
                    <span className="muted">{industryName(account.industry)}</span>
                  )}
                </span>
              </span>
            </th>
            <td>
              <span className={`chip ${account.status}`}>{t.accounts.statuses[account.status]}</span>
            </td>
            <td>
              <Owner id={account.assigned_user_id} />
            </td>
            <td className="muted">{moment(account.updated_at)}</td>
          </>
      )}
      texts={t.accounts.list}
    />
  );
}
