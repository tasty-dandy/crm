import { queryOptions } from "@tanstack/react-query";
import { useEffect } from "react";
import { request } from "../api/client.ts";
import type { Customer } from "../api/types/Customer.ts";
import type { CustomerAccount } from "../api/types/CustomerAccount.ts";
import type { CustomerContent } from "../api/types/CustomerContent.ts";
import type { Profile } from "../api/types/Profile.ts";

export const CUSTOMERS_PAGE = "/administration/comptes-clients";

/** Pages of a customer account, for those who administer it. */
export const customerPath = (id: string) => `/compte/${id}`;
export const adminsPath = (id: string) => `${customerPath(id)}/administrateurs`;

const LAST_SHOWN = "crm.customer";

/**
 * The customer account asked for, if the person administers it. When none is, the
 * last one shown in this browser, or the first.
 */
export function useCustomerShown(profile: Profile | undefined, asked: string | undefined) {
  const customers = profile?.customers ?? [];
  const find = (id: string | null) => customers.find((customer: Customer) => customer.id === id);
  const shown = asked ? find(asked) : (find(localStorage.getItem(LAST_SHOWN)) ?? customers[0]);
  const id = shown?.id;
  useEffect(() => {
    if (id) localStorage.setItem(LAST_SHOWN, id);
  }, [id]);
  return shown;
}

export const customersQuery = queryOptions({
  queryKey: ["customers"],
  queryFn: () => request<CustomerAccount[]>("GET", "/auth/customers"),
});

export const customerQuery = (id: string) =>
  queryOptions({
    queryKey: ["customers", id],
    queryFn: () => request<CustomerContent>("GET", `/auth/customers/${id}`),
  });
