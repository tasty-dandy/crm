import { keepPreviousData, queryOptions, useQuery, useQueryClient } from "@tanstack/react-query";
import { request } from "../api/client.ts";
import type { AccessProfiles } from "../api/types/AccessProfiles.ts";
import type { Connection } from "../api/types/Connection.ts";
import type { ApiLimit } from "../api/types/ApiLimit.ts";
import type { ConnectionDetail } from "../api/types/ConnectionDetail.ts";
import type { ConnectionPage } from "../api/types/ConnectionPage.ts";
import type { Grant } from "../api/types/Grant.ts";
import type { Member } from "../api/types/Member.ts";
import type { SettingsVersion } from "../api/types/SettingsVersion.ts";
import type { Environments } from "../api/types/Environments.ts";
import type { NextProvider } from "../api/types/NextProvider.ts";
import type { OidcProvider } from "../api/types/OidcProvider.ts";
import type { PendingInvitation } from "../api/types/PendingInvitation.ts";
import type { Profile } from "../api/types/Profile.ts";
import type { MemberProfile } from "../api/types/MemberProfile.ts";
import type { Role } from "../api/types/Role.ts";
import type { Team } from "../api/types/Team.ts";
import type { SetupState } from "../api/types/SetupState.ts";
import type { SignInPage } from "../api/types/SignInPage.ts";
import type { TenantAccess } from "../api/types/TenantAccess.ts";
import { lookAgain } from "./invitations.tsx";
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

/** What roles can grant. */
export function useGrants() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "permissions"],
    queryFn: () => api<Grant[]>("GET", "/permissions"),
  });
}

/** What the person lets applications do for them. Only for those who may. */
export function useAccessProfiles() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "access-profiles"],
    queryFn: () => api<AccessProfiles>("GET", "/access-profiles"),
  });
}

/** The programs that work for the person, even without the right to have some any more. */
export function useConnections() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "connections"],
    queryFn: () => api<Connection[]>("GET", "/connections"),
  });
}

/** One that makes too many calls is blocked, then goes on: seen without reloading. */
const HALF_A_MINUTE = 30_000;

/** Those of everyone, for whoever manages them. */
export function useCompanyConnections(query: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "connections", "all", query],
    queryFn: () => api<ConnectionPage>("GET", `/connections/all?${query}`),
    placeholderData: keepPreviousData,
    refetchInterval: HALF_A_MINUTE,
  });
}

export function useConnection(id: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "connections", "one", id],
    queryFn: () => api<ConnectionDetail>("GET", `/connections/${encodeURIComponent(id)}`),
    refetchInterval: HALF_A_MINUTE,
  });
}

/** How many calls each connection may make in a minute. */
export function useApiLimit() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "connections", "limit"],
    queryFn: () => api<ApiLimit>("GET", "/connections/limit"),
  });
}

/** What members get in one go. */
export function useProfiles() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "profiles"],
    queryFn: () => api<MemberProfile[]>("GET", "/profiles"),
  });
}

export function useTeams() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "teams"],
    queryFn: () => api<Team[]>("GET", "/teams"),
  });
}

/** Those that wait for an answer. Only for administrators. */
export function useInvitations() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "invitations"],
    queryFn: () => api<PendingInvitation[]>("GET", "/users/invitations"),
    refetchInterval: ({ state: { data } }) => lookAgain(data),
  });
}

/** The services to sign in with. Only for administrators. */
export function useProviders() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "providers"],
    queryFn: () => api<OidcProvider[]>("GET", "/oidc-providers"),
    enabled: tenant.is_admin,
  });
}

/** Where the tenant works, and where its settings are kept. Only for administrators. */
export function useEnvironments() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "environments"],
    queryFn: () => api<Environments>("GET", "/environments"),
    refetchInterval: ({ state: { data } }) => {
      const moving = data?.environments.some(({ open, failure }) => !open && !failure);
      return moving || data?.update?.step || data?.versions.some(leaves) ? 2_000 : false;
    },
    enabled: tenant.is_admin,
  });
}

/** On its way to the git repository. Later, something is wrong there. */
const leaves = ({ sent, created_at }: SettingsVersion) =>
  !sent && Date.now() - Date.parse(created_at) < 30_000;

/** The same as long as the form is open: its address is being copied. */
export function useNextProvider() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: ["next-provider", tenant.id],
    queryFn: () => api<NextProvider>("GET", "/oidc-providers/new"),
    staleTime: Infinity,
    gcTime: 0,
  });
}

/** Reads everything again after a change, refused or not: records change hands too. */
export function useRefresh() {
  const { tenant } = useTenant();
  const queryClient = useQueryClient();
  return () => queryClient.invalidateQueries({ queryKey: [tenant.id] });
}

/** The same, with what the person may do: the first copy locks the settings. */
export function useRefreshAccess() {
  const { tenant } = useTenant();
  const queryClient = useQueryClient();
  const refresh = useRefresh();
  return () =>
    Promise.all([
      refresh(),
      queryClient.invalidateQueries({ queryKey: accessQuery(tenant.id).queryKey }),
    ]);
}
