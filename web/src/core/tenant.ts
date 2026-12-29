import { useQueryClient } from "@tanstack/react-query";
import { createContext, useContext } from "react";
import { request } from "../api/client.ts";
import { ApiError } from "../api/error.ts";
import type { Role } from "../api/types/Role.ts";
import type { TenantAccess } from "../api/types/TenantAccess.ts";
import type { User } from "../api/types/User.ts";
import { t } from "../i18n/index.ts";

export interface TenantContext {
  tenant: TenantAccess;
  user: User;
  /** Start of its paths: empty at its own address. */
  base: string;
}

export const CurrentTenant = createContext<TenantContext | null>(null);

/** The CRM names itself the two roles that every tenant has. */
export function roleOf({
  is_admin,
  is_default,
  role_name,
}: Pick<TenantAccess, "is_admin" | "is_default" | "role_name">) {
  return is_admin ? t.common.administrator : is_default ? t.common.member : role_name;
}

export const roleName = ({ name, ...role }: Role) => roleOf({ ...role, role_name: name });

/** For display only: the server checks again. */
export function isAllowed(tenant: TenantAccess, permission: string) {
  return tenant.is_admin || tenant.permissions.includes(permission);
}

/** The tenant worked on, and what the person may do there. */
export function useTenant() {
  const context = useContext(CurrentTenant);
  if (!context) throw new Error("useTenant is only available inside a tenant");
  const { tenant, user, base } = context;
  const queryClient = useQueryClient();
  async function api<T>(method: string, path: string, body?: unknown) {
    try {
      return await request<T>(method, path, { body, tenant: tenant.id });
    } catch (error) {
      // The space was filled meanwhile: every screen must tell it.
      if (error instanceof ApiError && error.reason?.reason === "entry_blocked") {
        void queryClient.invalidateQueries({ queryKey: ["access", tenant.id] });
      }
      throw error;
    }
  }
  return {
    tenant,
    user,
    can: (permission: string) => isAllowed(tenant, permission),
    path: (path: string) => `${base}/${path}`,
    api,
  };
}
