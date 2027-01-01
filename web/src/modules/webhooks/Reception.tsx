import type { WebhookAlgorithm } from "../../api/types/WebhookAlgorithm.ts";
import type { WebhookEncoding } from "../../api/types/WebhookEncoding.ts";
import type { WebhookMethodSource } from "../../api/types/WebhookMethodSource.ts";
import type { WebhookSigned } from "../../api/types/WebhookSigned.ts";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { Radios, Select, TextInput } from "../../ui/controls.tsx";
import { type Draft, type ProofKind, readIn } from "./reception.ts";

/** What is told beside its field rather than in a note. */
const FIELDS = [
  "sender",
  "method_name",
  "proof.header",
  "proof.prefix",
  "proof.separator",
  "proof.timestamp_header",
];
export const isToldInReception = (error: unknown) =>
  FIELDS.some((field) => problemOf(error, field) !== null);

/** Who sends, which method it is, and the proof: what the messages of a service look like. */
export function Reception({
  sender,
  onSender,
  contractKey,
  draft,
  onDraft,
  error,
}: {
  sender: string;
  onSender: (sender: string) => void;
  /** `null` for a service that is not saved yet. */
  contractKey: string | null;
  draft: Draft;
  onDraft: (draft: Draft) => void;
  error: unknown;
}) {
  const texts = t.webhooks;
  const { hmac, api_key: key } = draft;
  const sign = (changes: Partial<Draft["hmac"]>) => onDraft({ ...draft, hmac: { ...hmac, ...changes } });
  const header = draft.method_source === "header";
  const typed = { autoComplete: "off", spellCheck: false, autoCapitalize: "off" };
  return (
    <section className="stack tight" aria-label={texts.reception}>
      <h3>{texts.reception}</h3>
      <div className="webhook-pair">
        <TextInput
          {...typed}
          label={texts.sender}
          help={contractKey === null ? texts.senderOfName : texts.senderHelp}
          optional={contractKey === null}
          required={contractKey !== null}
          placeholder="boutique-paris"
          value={sender}
          onChange={onSender}
          error={problemOf(error, "sender")}
        />
        {contractKey !== null && (
          <TextInput
            label={texts.contractKey}
            help={texts.contractKeyHelp}
            readOnly
            value={contractKey}
            onChange={() => undefined}
          />
        )}
      </div>
      <div className="webhook-pair">
        <Select
          label={texts.methodIn}
          value={draft.method_source}
          onChange={(source) => onDraft(readIn(draft, source as WebhookMethodSource))}
          options={[
            { value: "field", label: texts.methodSources.field },
            { value: "header", label: texts.methodSources.header },
          ]}
        />
        <TextInput
          {...typed}
          label={header ? texts.methodHeader : texts.methodField}
          required
          placeholder={header ? "X-Event-Type" : "_type"}
          value={draft.method_name}
          onChange={(method_name) => onDraft({ ...draft, method_name })}
          error={problemOf(error, "method_name")}
        />
      </div>
      <Radios<ProofKind>
        label={texts.identity}
        value={draft.kind}
        onChange={(kind) => onDraft({ ...draft, kind })}
        options={[
          { value: "hmac", label: texts.proofs.hmac, help: texts.hmacHelp },
          { value: "api_key", label: texts.proofs.api_key, help: texts.apiKeyHelp },
        ]}
      />
      {draft.kind === "hmac" ? (
        <>
          <div className="webhook-pair">
            <Select
              label={texts.algorithm}
              value={hmac.algorithm}
              onChange={(algorithm) => sign({ algorithm: algorithm as WebhookAlgorithm })}
              options={[
                { value: "sha256", label: "SHA-256" },
                { value: "sha512", label: "SHA-512" },
                { value: "sha1", label: texts.weak("SHA-1") },
              ]}
            />
            <Select
              label={texts.encoding}
              value={hmac.encoding}
              onChange={(encoding) => sign({ encoding: encoding as WebhookEncoding })}
              options={[
                { value: "hex", label: texts.encodings.hex },
                { value: "base64", label: "Base64" },
              ]}
            />
          </div>
          {hmac.algorithm === "sha1" && <p className="banner warm">{texts.weakHelp}</p>}
          <div className="webhook-pair">
            <TextInput
              {...typed}
              label={texts.signatureHeader}
              required
              value={hmac.header}
              onChange={(value) => sign({ header: value })}
              error={problemOf(error, "proof.header")}
            />
            <TextInput
              {...typed}
              label={texts.prefix}
              optional
              placeholder="sha256="
              value={hmac.prefix}
              onChange={(prefix) => sign({ prefix })}
              error={problemOf(error, "proof.prefix")}
            />
          </div>
          <Select
            label={texts.signed}
            value={hmac.signed}
            onChange={(signed) => sign({ signed: signed as WebhookSigned })}
            options={[
              { value: "body", label: texts.signedParts.body },
              { value: "timestamp_body", label: texts.signedParts.timestamp_body },
            ]}
          />
          {hmac.signed === "timestamp_body" && (
            <>
              <div className="webhook-pair">
                <TextInput
                  {...typed}
                  label={texts.timestampHeader}
                  required
                  value={hmac.timestamp_header}
                  onChange={(value) => sign({ timestamp_header: value })}
                  error={problemOf(error, "proof.timestamp_header")}
                />
                <TextInput
                  {...typed}
                  label={texts.separator}
                  optional
                  value={hmac.separator}
                  onChange={(separator) => sign({ separator })}
                  error={problemOf(error, "proof.separator")}
                />
              </div>
              <p className="muted">{texts.margin}</p>
            </>
          )}
          {header && <p className="banner warm">{texts.headerNotSigned}</p>}
        </>
      ) : (
        <div className="webhook-pair">
          <TextInput
            {...typed}
            label={texts.keyHeader}
            required
            value={key.header}
            onChange={(value) => onDraft({ ...draft, api_key: { ...key, header: value } })}
            error={problemOf(error, "proof.header")}
          />
          <TextInput
            {...typed}
            label={texts.prefix}
            optional
            placeholder="Bearer"
            value={key.prefix}
            onChange={(prefix) => onDraft({ ...draft, api_key: { ...key, prefix } })}
            error={problemOf(error, "proof.prefix")}
          />
        </div>
      )}
    </section>
  );
}
