import { queryOptions } from "@tanstack/react-query";
import { request } from "../api/client.ts";
import type { AllowedRegistries } from "../api/types/AllowedRegistries.ts";
import type { RegistryContent } from "../api/types/RegistryContent.ts";

export const REGISTRIES_PAGE = "/administration/registres";

export const registriesQuery = queryOptions({
  queryKey: ["registries"],
  queryFn: () => request<AllowedRegistries>("GET", "/auth/registries"),
});

/** Starts with the key of the list, so that forgetting the list forgets it too. */
export const registryQuery = (id: string) =>
  queryOptions({
    queryKey: ["registries", id],
    queryFn: () => request<RegistryContent>("GET", `/auth/registries/${id}`),
  });
