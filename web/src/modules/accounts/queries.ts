import {
  keepPreviousData,
  useInfiniteQuery,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query";
import type { AccountDetail } from "../../api/types/AccountDetail.ts";
import type { AccountInput } from "../../api/types/AccountInput.ts";
import type { AccountPage } from "../../api/types/AccountPage.ts";
import type { AccountUpdate } from "../../api/types/AccountUpdate.ts";
import type { AddressType } from "../../api/types/AddressType.ts";
import type { Event } from "../../api/types/Event.ts";
import type { ExtendedAccount } from "../../api/types/ExtendedAccount.ts";
import { useAction } from "../../api/useAction.ts";
import { useMembers } from "../../core/queries.ts";
import { useTenant } from "../../core/tenant.ts";

export const READ = "accounts.read";
export const WRITE = "accounts.write";
export const ARCHIVE = "accounts.archive";

export function useAccounts(query: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "accounts", "list", query],
    queryFn: () => api<AccountPage>("GET", `/accounts?${query}`),
    placeholderData: keepPreviousData,
  });
}

/** An account as it is, or as it was at some time. */
export function useAccount(id: string, at: string | null = null) {
  const { tenant, api } = useTenant();
  const query = at ? `?${new URLSearchParams({ at })}` : "";
  return useQuery({
    queryKey: [tenant.id, "accounts", id, "at", at],
    queryFn: () => api<AccountDetail>("GET", `/accounts/${id}${query}`),
  });
}

const HISTORY_PAGE = 20;

export function useHistory(id: string) {
  const { tenant, api } = useTenant();
  return useInfiniteQuery({
    queryKey: [tenant.id, "accounts", id, "history"],
    queryFn: ({ pageParam }) => {
      const query = new URLSearchParams({ limit: String(HISTORY_PAGE) });
      if (pageParam !== null) query.set("before", String(pageParam));
      return api<Event[]>("GET", `/accounts/${id}/history?${query}`);
    },
    initialPageParam: null as number | null,
    getNextPageParam: (page) => (page.length === HISTORY_PAGE ? page.at(-1)!.id : null),
  });
}

/** A change of an account, after which everything about it is read again. */
export function useAccountChange<Input, Output>(
  change: (input: Input) => Promise<Output>,
  onDone?: (output: Output) => void,
) {
  const { tenant } = useTenant();
  const queryClient = useQueryClient();
  return useAction({
    mutationFn: change,
    onSuccess: async (output) => {
      await queryClient.invalidateQueries({ queryKey: [tenant.id, "accounts"] });
      onDone?.(output);
    },
  });
}

export function useSaveAccount(id: string, onDone?: (account: ExtendedAccount) => void) {
  const { api } = useTenant();
  return useAccountChange(
    (update: AccountUpdate) => api<ExtendedAccount>("PUT", `/accounts/${id}`, update),
    onDone,
  );
}

/** What to send to change some fields and leave the others as they are. */
export function inputOf(account: ExtendedAccount, changes: Partial<AccountInput>): AccountInput {
  return {
    name: account.name,
    status: account.status,
    registration_number: account.registration_number,
    vat_number: account.vat_number,
    website: account.website,
    phone: account.phone,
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
  return (key) =>
    data ? (data.find((type) => type.key === key)?.label ?? "Type supprimé") : "…";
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
      label: member.active ? member.name : `${member.name} (accès coupé)`,
    })),
    { value: "", label: "Sans responsable" },
  ];
}
