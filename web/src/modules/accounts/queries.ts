import type { AccountDetail } from "../../api/types/AccountDetail.ts";
import type { AccountInput } from "../../api/types/AccountInput.ts";
import { useMembers } from "../../core/queries.ts";
import { useRecord, useRecordChange } from "../records/queries.ts";
import { ACCOUNTS } from "./kind.ts";
import { t } from "../../i18n/index.ts";

/** The account with this id, for its name. */
export function useAccount(id: string) {
  return useRecord<AccountDetail>(ACCOUNTS, id);
}

/** A change of an account, after which everything about it is read again. */
export function useAccountChange<Input, Output>(
  change: (input: Input) => Promise<Output>,
  onDone?: (output: Output) => void,
  onSaved?: () => void,
) {
  return useRecordChange(ACCOUNTS, change, onDone, onSaved);
}

/** What to send to change some fields and leave the others as they are. */
export function inputOf(account: AccountDetail, changes: Partial<AccountInput>): AccountInput {
  return {
    name: account.name,
    status: account.status,
    registration_number: account.registration_number,
    vat_number: account.vat_number,
    website: account.website,
    industry_id: account.industry_id,
    parent_id: account.parent_id,
    assigned_user_id: account.assigned_user_id,
    extended: account.extended,
    ...changes,
  };
}

/** Names of the members, by id. */
export function useMemberNames(): (id: string) => string {
  const { data } = useMembers();
  const names = new Map(data?.map((member) => [member.id, member.name]));
  return (id) => names.get(id) ?? "…";
}

/** People who can be in charge, and the one who already is. */
export function useOwnerOptions(current: string | null) {
  const { data } = useMembers();
  const members = (data ?? []).filter((member) => member.active || member.id === current);
  return [
    ...members.map((member) => ({
      value: member.id,
      label: member.active ? member.name : t.accounts.accessClosed(member.name),
    })),
    { value: "", label: t.accounts.noOwner },
  ];
}
