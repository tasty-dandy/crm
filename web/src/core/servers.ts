import { queryOptions } from "@tanstack/react-query";
import { request } from "../api/client.ts";
import type { DatabaseServer } from "../api/types/DatabaseServer.ts";
import type { ServerContent } from "../api/types/ServerContent.ts";

export const SERVERS_PAGE = "/administration/serveurs";
export const GIGABYTE = 1e9;

export const serversQuery = queryOptions({
  queryKey: ["servers"],
  queryFn: () => request<DatabaseServer[]>("GET", "/auth/servers"),
});

/** Starts with the key of the list, so that forgetting the list forgets it too. */
export const serverQuery = (id: string) =>
  queryOptions({
    queryKey: ["servers", id],
    queryFn: () => request<ServerContent>("GET", `/auth/servers/${id}`),
  });

/** In bytes. Nothing if the CRM was not told what it may use. */
export function spaceOf({ space_gb }: DatabaseServer): number | null {
  return space_gb && space_gb * GIGABYTE;
}
