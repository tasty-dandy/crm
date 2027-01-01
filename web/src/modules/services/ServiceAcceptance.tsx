/** What a company sends to an outside service only leaves its production once accepted. */
import type { Labels } from "../../api/types/Labels.ts";
import type { NewCode } from "../../api/types/NewCode.ts";
import type { Sends } from "../../api/types/Sends.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { enumeration } from "../../i18n/words.ts";
import { Checkbox, PasswordInput } from "../../ui/controls.tsx";
import type { Script } from "./draft.ts";

/** The key, for the production only. */
export interface TypedKey {
  value: string;
  onChange: (value: string) => void;
  error: string | null;
}

/** In the order that they run. */
const SCRIPTS: Script[] = ["parameters", "body", "keep"];

const siteName = (site: string) => site.replace(/^https?:\/\//, "");
const toldAs = (what: Labels[]) =>
  what.length > 0 ? enumeration(what.map((one) => named(one))) : t.services.sendsNothing;

export function ServiceAcceptance({
  code: { labels, module, sent },
  sends,
  accepted,
  onAccept,
  typedKey,
}: {
  code: NewCode;
  sends: Sends;
  accepted: boolean;
  onAccept: (accepted: boolean) => void;
  /** `null`: it needs none, or the production has it. */
  typedKey: TypedKey | null;
}) {
  const texts = t.services;
  const name = named(labels);
  const before = (text: string, now: string) => text !== now && texts.before(text);
  return (
    <section className="card stack" aria-label={name}>
      <div>
        <h2>{texts.calls(named(module))}</h2>
        <p className="muted">{sent ? texts.callsChanged : texts.callsHelp}</p>
      </div>
      <dl className="details">
        <div>
          <dt>{texts.service}</dt>
          <dd>{name}</dd>
        </div>
        <div>
          <dt>{texts.to}</dt>
          <dd>
            {siteName(sends.site)}
            {sent && <Before text={before(siteName(sent.site), siteName(sends.site))} />}
          </dd>
        </div>
        <div>
          <dt>{texts.sending}</dt>
          <dd>
            {toldAs(sends.what)}
            {sent && <Before text={before(toldAs(sent.what), toldAs(sends.what))} />}
          </dd>
        </div>
        <div>
          <dt>{texts.effect}</dt>
          <dd>{sends.changes ? texts.effects.changes : texts.effects.reads}</dd>
        </div>
      </dl>
      {SCRIPTS.map((script) => {
        const now = sends.scripts[script] ?? "";
        const then = sent?.scripts[script] ?? "";
        if (!now && !then) return null;
        return (
          <div key={script} className="stack tight">
            <h3>{texts.scripts[script]}</h3>
            <pre className="event-content">{now || texts.noScript}</pre>
            {sent && then !== now && (
              <details>
                <summary>{texts.scriptBefore}</summary>
                <pre className="event-content">{then || texts.noScript}</pre>
              </details>
            )}
          </div>
        );
      })}
      {typedKey && <KeyInput {...typedKey} />}
      <Checkbox label={texts.accept} checked={accepted} onChange={onAccept} />
    </section>
  );
}

const Before = ({ text }: { text: string | false }) =>
  text && <span className="muted service-before">{text}</span>;

const KeyInput = ({ value, onChange, error }: TypedKey) => (
  <PasswordInput
    label={t.services.accessKey}
    help={t.services.keyForProduction}
    error={error}
    value={value}
    onChange={onChange}
    autoComplete="new-password"
  />
);

/** A service that production accepted already, and that still waits for its key. */
export function KeyMissing({ name, site, ...key }: TypedKey & { name: string; site: string }) {
  return (
    <section className="card stack" aria-label={name}>
      <div>
        <h2>{t.services.keyAsked(name)}</h2>
        <p className="muted">
          {t.services.to}
          {t.common.colon}
          {siteName(site)}
        </p>
      </div>
      <KeyInput {...key} />
    </section>
  );
}
