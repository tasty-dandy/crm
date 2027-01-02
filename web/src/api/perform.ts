import type { Reason } from "../i18n/words.ts";
import { request } from "./client.ts";
import { ApiError } from "./error.ts";
import type { Action } from "./types/Action.ts";

type Told = Pick<Action<unknown>, "key" | "off">;

/** Refuses what the server would: its reason is told the same way. */
export function checkOffered(action: Told) {
  if (action.off) throw new ApiError(409, "conflict", null, action.off as Reason);
}

/**
 * For an action that the server told, about the whole CRM. In a tenant, `useTenant` has its own.
 * See « Boutons et actions » in the README.
 */
export async function perform<T>(action: Told, method: string, path: string, body?: unknown) {
  checkOffered(action);
  return request<T>(method, path, { body });
}
