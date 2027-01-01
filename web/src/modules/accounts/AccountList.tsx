import type { Account } from "../../api/types/Account.ts";
import { useTenant } from "../../core/tenant.ts";
import { Opener } from "../../ui/controls.tsx";
import { moment } from "../../ui/format.ts";
import { colorOf, LetterTile } from "../../ui/tiles.tsx";
import { Owner, OwnerFilter } from "../records/owner.tsx";
import { type Cells, RecordList } from "../records/RecordList.tsx";
import { useIndustries, useIndustryNames } from "./industries.ts";
import { keyOptions } from "../schemas/valueTree.ts";
import { ACCOUNTS, statusOptions } from "./kind.ts";
import { t } from "../../i18n/index.ts";

export function AccountList() {
  const { path } = useTenant();
  const industries = useIndustries();
  const industryName = useIndustryNames().short;
  const cells: Cells<Account> = {
    name: (account) => (
      <th scope="row">
        <span className="identity">
          <LetterTile name={account.name} color={colorOf(account.industry ?? account.name)} />
          <span className="lines">
            <Opener to={path(`comptes/${account.id}`)}>{account.name}</Opener>
            {account.industry && <span className="muted">{industryName(account.industry)}</span>}
          </span>
        </span>
      </th>
    ),
    status: ({ status }) => (
      <td>
        <span className={`chip ${status}`}>{t.accounts.statuses[status]}</span>
      </td>
    ),
    assigned_user_id: (account) => (
      <td>
        <Owner id={account.assigned_user_id} />
      </td>
    ),
    updated_at: (account) => <td className="muted">{moment(account.updated_at)}</td>,
  };
  return (
    <RecordList<Account>
      kind={ACCOUNTS}
      filters={{
        status: {
          name: "statut",
          control: ({ label, value, onChange }) => (
            <select
              aria-label={label}
              value={value}
              onChange={(event) => onChange(event.target.value)}
            >
              <option value="">{t.accounts.allStatuses}</option>
              {statusOptions().map((status) => (
                <option key={status.value} value={status.value}>
                  {status.label}
                </option>
              ))}
            </select>
          ),
        },
        assigned_user_id: {
          name: "responsable",
          control: (tools) => <OwnerFilter kind={ACCOUNTS} {...tools} />,
        },
        industry: {
          name: "secteur",
          control: ({ label, value, onChange }) => (
            <select
              aria-label={label}
              value={value}
              onChange={(event) => onChange(event.target.value)}
            >
              <option value="">{t.accounts.allIndustries}</option>
              {keyOptions(industries.data ?? [], value).map((industry) => (
                <option key={industry.value} value={industry.value}>
                  {industry.label}
                </option>
              ))}
            </select>
          ),
        },
      }}
      cell={({ key }, account) => cells[key]?.(account)}
      texts={t.accounts.list}
    />
  );
}
