/**
 * Keeps what someone is arranging while they are on the page of a guard. In this tab only: it
 * outlives a reload, and nobody else sees it.
 */
import type { Draft, GuardPlace } from "./draft.ts";
import type { Panel } from "./editor.ts";

export interface Kept {
  draft: Draft;
  panel: Panel;
  /** Record that the screen was seen with. */
  example: string | null;
  tabs: Record<string, string>;
  /** Where the guard goes. */
  target: { key: string; place: GuardPlace };
}

/** In the address of the page that takes it back. */
export const RESUMED = "reprise";

const nameOf = (tenant: string, screen: string) => `crm.arrange.${tenant}.${screen}`;

export function keep(tenant: string, screen: string, kept: Kept) {
  sessionStorage.setItem(nameOf(tenant, screen), JSON.stringify(kept));
}

export function kept(tenant: string, screen: string): Kept | null {
  try {
    const text = sessionStorage.getItem(nameOf(tenant, screen));
    return text ? (JSON.parse(text) as Kept) : null;
  } catch {
    return null;
  }
}

export const forget = (tenant: string, screen: string) =>
  sessionStorage.removeItem(nameOf(tenant, screen));
