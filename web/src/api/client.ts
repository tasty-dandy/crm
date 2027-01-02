import type { Reason } from "../i18n/words.ts";
import { ApiError } from "./error.ts";
import { whyIn } from "./overrides.ts";
import type { ErrorCode } from "./types/ErrorCode.ts";
import { currentToken, signOut } from "./session.ts";

interface Options {
  /** A file is sent as it is. */
  body?: unknown;
  /** Tenant the request is about. */
  tenant?: string;
  /** The request goes on, even if its page is left before the answer. */
  keepalive?: boolean;
  /** Whoever asks knows what it takes from the views that connections read. */
  accepted?: boolean;
  /** The answer is a file. */
  file?: boolean;
}

export async function request<T>(
  method: string,
  path: string,
  { body, tenant, keepalive = false, accepted = false, file = false }: Options = {},
): Promise<T> {
  const token = currentToken();
  const headers = new Headers();
  if (token) headers.set("authorization", `Bearer ${token}`);
  if (tenant) headers.set("x-tenant", tenant);
  if (accepted) headers.set("x-accept-broken-views", "true");
  const why = whyIn(method, path);
  // A header only holds plain letters.
  if (why) headers.set("x-override-reason", encodeURIComponent(why));
  const isFile = body instanceof Blob;
  if (body !== undefined) {
    headers.set("content-type", isFile ? "application/octet-stream" : "application/json");
  }

  let response: Response;
  try {
    response = await fetch(`/api${path}`, {
      method,
      headers,
      body: body === undefined ? null : isFile ? body : JSON.stringify(body),
      keepalive,
    });
  } catch {
    throw new ApiError(0, "unreachable");
  }
  if (response.ok) {
    if (file) return (await response.blob()) as T;
    return (response.status === 204 ? undefined : await response.json()) as T;
  }
  // The session ended, unless another one was opened meanwhile.
  if (response.status === 401 && token && token === currentToken()) signOut();
  const error = await errorOf(response);
  error.call = { method, path };
  throw error;
}

async function errorOf(response: Response): Promise<ApiError> {
  const { status } = response;
  // Those two also tell that something else than the CRM did not work.
  if (status >= 500 && status !== 502 && status !== 503) return new ApiError(status, "internal");
  try {
    const { error } = (await response.json()) as { error: Refusal };
    return refusal(error, status);
  } catch {
    return new ApiError(status, "unreadable");
  }
}

/** What the server tells of an error, here or in an answer. */
export function refusal(error: Refusal, status = 0): ApiError {
  return new ApiError(status, error.code, error.field, "reason" in error ? error : null);
}

/** The details of the reason are next to it. */
export type Refusal = { code: ErrorCode; field?: string } & (Reason | object);
