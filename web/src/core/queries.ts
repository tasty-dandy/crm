import { queryOptions, useQuery, useQueryClient } from "@tanstack/react-query";
import { request } from "../api/client.ts";
import type { Member } from "../api/types/Member.ts";
import type { PendingInvitation } from "../api/types/PendingInvitation.ts";
import type { Profile } from "../api/types/Profile.ts";
import type { Role } from "../api/types/Role.ts";
import type { SetupState } from "../api/types/SetupState.ts";
import type { SignInPage } from "../api/types/SignInPage.ts";
import type { TenantAccess } from "../api/types/TenantAccess.ts";
import { useTenant } from "./tenant.ts";

export const profileQuery = queryOptions({
  queryKey: ["profile"],
  queryFn: () => request<Profile>("GET", "/auth/me"),
});

/** What the person may do in a tenant: only its own database tells it. */
export const accessQuery = (tenant: string) =>
  queryOptions({
    queryKey: ["access", tenant],
    queryFn: () => request<TenantAccess>("GET", `/auth/access/${tenant}`),
  });

/** Whether the CRM is still empty. */
export const setupQuery = queryOptions({
  queryKey: ["setup"],
  queryFn: () => request<SetupState>("GET", "/auth/setup"),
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

export function useRoles() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "roles"],
    queryFn: () => api<Role[]>("GET", "/roles"),
  });
}

/** Those that wait for an answer. Only for administrators. */
export function useInvitations() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "invitations"],
    queryFn: () => api<PendingInvitation[]>("GET", "/users/invitations"),
  });
}

/** Reads everything again after a change, refused or not: records change hands too. */
export function useRefresh() {
  const { tenant } = useTenant();
  const queryClient = useQueryClient();
  return () => queryClient.invalidateQueries({ queryKey: [tenant.id] });
}
