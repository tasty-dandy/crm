/** How the messages of a service say what they are, and who sends them, while it is typed. */
import type { IncomingError } from "../../api/types/IncomingError.ts";
import type { WebhookApiKey } from "../../api/types/WebhookApiKey.ts";
import type { WebhookProof } from "../../api/types/WebhookProof.ts";
import type { WebhookReceptionInput } from "../../api/types/WebhookReceptionInput.ts";
import type { WebhookSignature } from "../../api/types/WebhookSignature.ts";

export type ProofKind = WebhookProof["kind"];

/** Both ways are kept: whoever looks at the other one loses nothing. */
export interface Draft {
  method_source: WebhookReceptionInput["method_source"];
  method_name: string;
  kind: ProofKind;
  hmac: WebhookSignature;
  api_key: WebhookApiKey;
}

/** What most senders do. */
export const METHOD_FIELD = "_type";
const SIGNATURE: WebhookSignature = {
  algorithm: "sha256",
  signed: "body",
  separator: ".",
  encoding: "hex",
  header: "X-Signature",
  prefix: "",
  timestamp_header: "X-Timestamp",
};
const API_KEY: WebhookApiKey = { header: "Authorization", prefix: "Bearer" };

export function draftOf(saved?: WebhookReceptionInput): Draft {
  const proof = saved?.proof;
  const draft: Draft = {
    method_source: saved?.method_source ?? "field",
    method_name: saved?.method_name ?? METHOD_FIELD,
    kind: proof?.kind ?? "hmac",
    hmac: SIGNATURE,
    api_key: API_KEY,
  };
  if (proof?.kind === "hmac") {
    const { kind: _, ...hmac } = proof;
    draft.hmac = hmac;
  } else if (proof) {
    const { kind: _, ...key } = proof;
    draft.api_key = key;
  }
  return draft;
}

export function receptionOf(draft: Draft): WebhookReceptionInput {
  const { method_source, method_name } = draft;
  const proof: WebhookProof =
    draft.kind === "hmac"
      ? { kind: "hmac", ...draft.hmac }
      : { kind: "api_key", ...draft.api_key };
  return { method_source, method_name, proof };
}

/** What would be saved is the same. Nothing typed for the other way counts. */
export const sameReception = (one: Draft, other: Draft) =>
  JSON.stringify(receptionOf(one)) === JSON.stringify(receptionOf(other));

/** The usual name of the field is no header: it goes away, and comes back. */
export function readIn(draft: Draft, method_source: Draft["method_source"]): Draft {
  const { method_name } = draft;
  if (method_source === draft.method_source) return draft;
  if (method_source === "header") {
    return { ...draft, method_source, method_name: method_name === METHOD_FIELD ? "" : method_name };
  }
  return { ...draft, method_source, method_name: method_name || METHOD_FIELD };
}

/** The fields that are not as the contract says, by what is wrong with them. */
export function faultsOf(error: IncomingError | null) {
  const faults = error?.reason === "off_contract" ? error.faults : [];
  const fields = (wrong: string) =>
    faults.filter((fault) => fault.wrong === wrong).map(({ field }) => field);
  return { missing: fields("missing"), type: fields("type"), unknown: fields("unknown"), value: fields("value") };
}
