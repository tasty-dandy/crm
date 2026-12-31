/**
 * Keeps what someone is setting while they are on another page, such as that of a guard. In this
 * tab only: it outlives a reload, and nobody else sees it.
 */

/** In the address of the page that takes it back. */
export const RESUMED = "reprise";

/** `name`: what is being set. Each has its own. */
export function keep(tenant: string, name: string, kept: unknown) {
  sessionStorage.setItem(nameOf(tenant, name), JSON.stringify(kept));
}

export function kept<Kept>(tenant: string, name: string): Kept | null {
  try {
    const text = sessionStorage.getItem(nameOf(tenant, name));
    return text ? (JSON.parse(text) as Kept) : null;
  } catch {
    return null;
  }
}

export const forget = (tenant: string, name: string) =>
  sessionStorage.removeItem(nameOf(tenant, name));

const nameOf = (tenant: string, name: string) => `crm.arrange.${tenant}.${name}`;

/** Without a question mark when there is nothing after it. */
export const addressWith = (path: string, query: URLSearchParams) =>
  query.size > 0 ? `${path}?${query}` : path;
