/** The services that people of a tenant can sign in with. */
import type { Failure, Reason } from "../i18n/words.ts";
import { ApiError } from "../api/error.ts";
import type { TestedIdentity } from "../api/types/TestedIdentity.ts";

export const PROVIDERS_PAGE = "reglages/connexion";

export type Kind = "microsoft" | "google" | "other";

export const KIND_NAMES = { microsoft: "Microsoft", google: "Google" };
const GOOGLE = "https://accounts.google.com";
const MICROSOFT = /^https:\/\/login\.microsoftonline\.com\/([^/]+)\/v2\.0$/;

/** Microsoft gives the id of a directory, not an address. */
export function issuerOf(kind: Kind, typed: string): string {
  if (kind === "google") return GOOGLE;
  const value = typed.trim();
  return kind === "microsoft"
    ? `https://login.microsoftonline.com/${encodeURIComponent(value)}/v2.0`
    : value;
}

/** What `issuerOf` was made from. */
export function readIssuer(issuer: string): { kind: Kind; typed: string } {
  const directory = MICROSOFT.exec(issuer)?.[1];
  if (directory) return { kind: "microsoft", typed: decodeURIComponent(directory) };
  return issuer === GOOGLE ? { kind: "google", typed: "" } : { kind: "other", typed: issuer };
}

/** Several can be pasted at once, with their @ or not. */
export const domainsOf = (typed: string) => typed.split(/[\s,;]+/).filter(Boolean);

/** What the pages of the settings are told once back from a test. */
export interface TestOutcome {
  tested?: TestedIdentity & { id: string };
  /** An error cannot be kept as it is in the history of the browser. */
  failed?: { status: number; failure: Failure; field: string | null; reason: Reason | null };
}

export function outcomeOf(error: unknown): TestOutcome {
  const { status, failure, field, reason } =
    error instanceof ApiError ? error : new ApiError(0, "unfinished");
  return { failed: { status, failure, field, reason } };
}

export const failureIn = (outcome: TestOutcome | null) =>
  outcome?.failed
    ? new ApiError(
        outcome.failed.status,
        outcome.failed.failure,
        outcome.failed.field,
        outcome.failed.reason,
      )
    : null;

/** The e-mail address that this tab already sent to a provider. */
const REDIRECTED = "crm.oidc.sent";

export const rememberRedirection = (email: string) => sessionStorage.setItem(REDIRECTED, email);
export const wasRedirected = (email: string) => sessionStorage.getItem(REDIRECTED) === email;
export const forgetRedirection = () => sessionStorage.removeItem(REDIRECTED);
