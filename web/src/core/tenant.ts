import { useQueryClient } from "@tanstack/react-query";
import { createContext, useContext } from "react";
import { request, sendFile } from "../api/client.ts";
import { ApiError } from "../api/error.ts";
import type { Action } from "../api/types/Action.ts";
import type { Production } from "../api/types/Production.ts";
import type { MemberProfile } from "../api/types/MemberProfile.ts";
import type { ReadView } from "../api/types/ReadView.ts";
import type { Role } from "../api/types/Role.ts";
import type { Similar } from "../api/types/Similar.ts";
import type { TenantAccess } from "../api/types/TenantAccess.ts";
import type { User } from "../api/types/User.ts";
import { t } from "../i18n/index.ts";
import type { Reason } from "../i18n/words.ts";

export interface TenantContext {
  tenant: TenantAccess;
  user: User;
  /** The tenant that this one is a copy of, if it is one. */
  production: Production | null;
  /** Start of its paths: empty at its own address. */
  base: string;
}

/** Refusals that concern more than what was asked. */
const TOLD_EVERYWHERE = [
  "entry_blocked",
  "settings_locked",
  "other_batch_open",
  "copy_behind",
  "copy_in_progress",
  "update_in_progress",
  "records_paused",
  "no_access",
];

export const CurrentTenant = createContext<TenantContext | null>(null);

/** Asks whether to go on with what takes something from the views that connections read. */
export const AskAboutViews = createContext<(views: ReadView[]) => Promise<boolean>>(() =>
  Promise.resolve(false),
);

/** Asks whether what is being saved is another record than those that look like it. */
export const AskAboutSimilar = createContext<(similar: Similar) => Promise<boolean>>(() =>
  Promise.resolve(false),
);

/** The CRM names itself the two roles that every tenant has, and their profiles. */
export const roleName = ({ is_admin, is_default, name }: Role) =>
  is_admin ? t.common.administrator : is_default ? t.common.member : name;

export const profileName = ({ builtin, name }: Pick<MemberProfile, "builtin" | "name">) =>
  builtin === "admin" ? t.common.administrator : builtin === "default" ? t.common.member : name;

/** That of someone who enters a tenant. */
export const profileOf = ({
  profile_builtin,
  profile_name,
}: Pick<TenantAccess, "profile_builtin" | "profile_name">) =>
  profileName({ builtin: profile_builtin, name: profile_name });

const viewsRead = (error: unknown) =>
  error instanceof ApiError && error.reason?.reason === "views_read" ? error.reason.views : null;

const similarTo = (error: unknown) =>
  error instanceof ApiError && error.reason?.reason === "similar_records" ? error.reason : null;

/** For display only: the server checks again. */
export function isAllowed(tenant: TenantAccess, permission: string) {
  return tenant.is_admin || tenant.permissions.includes(permission);
}

/** The tenant worked on, and what the person may do there. */
export function useTenant() {
  const context = useContext(CurrentTenant);
  if (!context) throw new Error("useTenant is only available inside a tenant");
  const { tenant, user, production, base } = context;
  const queryClient = useQueryClient();
  const askAboutViews = useContext(AskAboutViews);
  const askAboutSimilar = useContext(AskAboutSimilar);
  async function api<T>(method: string, path: string, body?: unknown, { file = false } = {}) {
    const send = (agreed: { accepted?: boolean; another?: boolean }): Promise<T> =>
      request<T>(method, path, { body, tenant: tenant.id, file, ...agreed }).catch(
        async (error: unknown) => {
          // Nothing is saved yet, whatever it changes.
          const views = viewsRead(error);
          if (views && !agreed.accepted && (await askAboutViews(views))) {
            return send({ ...agreed, accepted: true });
          }
          const similar = similarTo(error);
          if (similar && !agreed.another && (await askAboutSimilar(similar))) {
            return send({ ...agreed, another: true });
          }
          throw error;
        },
      );
    const lookAgain = () =>
      void queryClient.invalidateQueries({ queryKey: ["access", tenant.id] });
    try {
      const answer = await send({});
      // The band of a copy counts what changed in its settings.
      if (production && method !== "GET") lookAgain();
      return answer;
    } catch (error) {
      // Blocked or gone meanwhile: every screen must tell it.
      if (error instanceof ApiError && TOLD_EVERYWHERE.includes(error.reason?.reason ?? "")) {
        lookAgain();
      }
      throw error;
    }
  }
  /** For an action that the server told: see « Boutons et actions » in the README. */
  function perform<T>(
    action: Pick<Action<unknown>, "key" | "off">,
    method: string,
    path: string,
    body?: unknown,
    /** `file`: the answer is one, as a `Blob`. */
    answer?: { file?: boolean },
  ) {
    // As the server would refuse it: its reason is told the same way.
    if (action.off) throw new ApiError(409, "conflict", null, action.off as Reason);
    return api<T>(method, path, body, answer);
  }
  /** Sends a file, and tells how far it is. */
  function send<T>(path: string, file: File, onProgress: (part: number) => void, signal: AbortSignal) {
    return sendFile<T>(path, file, { tenant: tenant.id, onProgress, signal });
  }
  return {
    tenant,
    user,
    production,
    can: (permission: string) => isAllowed(tenant, permission),
    path: (path: string) => `${base}/${path}`,
    api,
    send,
    perform,
  };
}
