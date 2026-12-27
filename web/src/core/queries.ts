import { queryOptions, useQuery } from "@tanstack/react-query";
import { request } from "../api/client.ts";
import type { Member } from "../api/types/Member.ts";
import type { Profile } from "../api/types/Profile.ts";
import type { SignInPage } from "../api/types/SignInPage.ts";
import { useTenant } from "./tenant.ts";

export const profileQuery = queryOptions({
  queryKey: ["profile"],
  queryFn: () => request<Profile>("GET", "/auth/me"),
});

export const signInPageQuery = (slug: string) =>
  queryOptions({
    queryKey: ["sign-in-page", slug],
    queryFn: () => request<SignInPage>("GET", `/auth/tenants/${encodeURIComponent(slug)}`),
  });

export function useMembers() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "members"],
    queryFn: () => api<Member[]>("GET", "/users"),
  });
}
