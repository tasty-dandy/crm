import { useQuery, useQueryClient } from "@tanstack/react-query";
import type { AccountDetail } from "../../api/types/AccountDetail.ts";
import type { AccountInput } from "../../api/types/AccountInput.ts";
import type { AddressType } from "../../api/types/AddressType.ts";
import { useAction } from "../../api/useAction.ts";
import { useMembers } from "../../core/queries.ts";
import { useTenant } from "../../core/tenant.ts";
import { useRecord, useRecordChange } from "../records/queries.ts";
import { ACCOUNTS } from "./kind.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";

/** The account with this id, for its name. */
export function useAccount(id: string) {
  return useRecord<AccountDetail>(ACCOUNTS, id);
}

/** A change of an account, after which everything about it is read again. */
export function useAccountChange<Input, Output>(
  change: (input: Input) => Promise<Output>,
  onDone?: (output: Output) => void,
) {
  return useRecordChange(ACCOUNTS, change, onDone);
}

/** What to send to change some fields and leave the others as they are. */
export function inputOf(account: AccountDetail, changes: Partial<AccountInput>): AccountInput {
  return {
    name: account.name,
    status: account.status,
    registration_number: account.registration_number,
    vat_number: account.vat_number,
    website: account.website,
    industry: account.industry,
    parent_id: account.parent_id,
    assigned_user_id: account.assigned_user_id,
    extended: account.extended,
    ...changes,
  };
}

/** The types of address, archived ones included, in the order of the list. */
export function useAddressTypes() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "accounts", "address-types"],
    queryFn: () => api<AddressType[]>("GET", "/accounts/address-types"),
  });
}

/** Name of a type of address, by key. */
export function useAddressTypeNames(): (key: string) => string {
  const { data } = useAddressTypes();
  return (key) => {
    if (!data) return "…";
    const type = data.find((type) => type.key === key);
    return type ? named(type.labels) : t.accounts.deletedType;
  };
}

/** A change of the list, after which it is read again, even if refused. */
export function useAddressTypeChange<Input>(
  change: (input: Input) => Promise<unknown>,
  onDone?: () => void,
) {
  const { tenant } = useTenant();
  const queryClient = useQueryClient();
  const refresh = () =>
    queryClient.invalidateQueries({ queryKey: [tenant.id, "accounts", "address-types"] });
  return useAction({
    mutationFn: change,
    onSuccess: async () => {
      await refresh();
      onDone?.();
    },
    onError: () => void refresh(),
  });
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
