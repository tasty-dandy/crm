import type { AccountDetail } from "../../api/types/AccountDetail.ts";
import type { AccountInput } from "../../api/types/AccountInput.ts";
import { useRecord, useRecordChange } from "../records/queries.ts";
import { ACCOUNTS } from "./kind.ts";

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
    country: account.country,
    registration_number: account.registration_number,
    vat_number: account.vat_number,
    website: account.website,
    industry: account.industry,
    parent_id: account.parent_id,
    assigned_user_id: account.assigned_user_id,
    extended: account.extended,
    // Those that are not sent stay as they are.
    specializations: {},
    ...changes,
  };
}
