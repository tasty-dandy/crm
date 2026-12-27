import { currentToken, signOut } from "./session.ts";

export class ApiError extends Error {
  /** 0 when the server could not be reached. */
  readonly status: number;
  /** Path of the value refused, when one is to blame: `extended.sites[0].city`. */
  readonly field: string | null;

  constructor(status: number, message: string, field: string | null = null) {
    super(message);
    this.status = status;
    this.field = field;
  }
}

interface Options {
  body?: unknown;
  /** Tenant the request is about. */
  tenant?: string;
}

export async function request<T>(
  method: string,
  path: string,
  { body, tenant }: Options = {},
): Promise<T> {
  const token = currentToken();
  const headers = new Headers();
  if (token) headers.set("authorization", `Bearer ${token}`);
  if (tenant) headers.set("x-tenant", tenant);
  if (body !== undefined) headers.set("content-type", "application/json");

  let response: Response;
  try {
    response = await fetch(`/api${path}`, {
      method,
      headers,
      body: body === undefined ? null : JSON.stringify(body),
    });
  } catch {
    throw new ApiError(0, "Le serveur ne répond pas. Vérifiez votre connexion, puis réessayez.");
  }
  if (response.ok) {
    return (response.status === 204 ? undefined : await response.json()) as T;
  }
  // The session ended, unless another one was opened meanwhile.
  if (response.status === 401 && token && token === currentToken()) signOut();
  throw await errorOf(response);
}

async function errorOf(response: Response): Promise<ApiError> {
  const { status } = response;
  if (status >= 500 && status !== 502) {
    return new ApiError(status, "Le serveur a rencontré un problème. Réessayez dans un instant.");
  }
  try {
    const { error } = (await response.json()) as { error: { message: string } };
    const [, field, reason] = /^([a-z][\w.[\]]*) : (.+)$/s.exec(error.message) ?? [];
    return new ApiError(status, sentence(reason ?? error.message), field);
  } catch {
    return new ApiError(
      status,
      "Le serveur ne répond pas correctement. Réessayez dans un instant.",
    );
  }
}

/** The API writes its messages without a capital nor a full stop. */
export function sentence(message: string): string {
  const text = message.charAt(0).toUpperCase() + message.slice(1);
  return /[.!?)]$/.test(text) ? text : `${text}.`;
}
