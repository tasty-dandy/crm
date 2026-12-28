import { queryOptions } from "@tanstack/react-query";
import { request } from "../api/client.ts";
import type { CustomerAccount } from "../api/types/CustomerAccount.ts";
import type { CustomerContent } from "../api/types/CustomerContent.ts";

export const CUSTOMERS_PAGE = "/administration/comptes-clients";

export const customersQuery = queryOptions({
  queryKey: ["customers"],
  queryFn: () => request<CustomerAccount[]>("GET", "/auth/customers"),
});

export const customerQuery = (id: string) =>
  queryOptions({
    queryKey: ["customers", id],
    queryFn: () => request<CustomerContent>("GET", `/auth/customers/${id}`),
  });
