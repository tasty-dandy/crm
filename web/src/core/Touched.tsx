/** The messages already received that a change of the settings concerns. */
import type { MessagesTouched } from "../api/types/MessagesTouched.ts";
import { t } from "../i18n/index.ts";

export function Touched({ messages: { count, at_once } }: { messages: MessagesTouched }) {
  const texts = t.webhooks.retention;
  if (count === 0) return null;
  return (
    <>
      <p>{texts.touched(count)}</p>
      {at_once > 0 && (
        <p className="banner warm">
          <strong>{texts.atOnce(at_once)}</strong>
        </p>
      )}
    </>
  );
}

/** Before a version goes to the production. */
export function TouchedCard({ messages }: { messages: MessagesTouched }) {
  if (messages.count === 0) return null;
  const title = t.webhooks.retention.received;
  return (
    <section className="card stack" aria-label={title}>
      <h2>{title}</h2>
      <Touched messages={messages} />
    </section>
  );
}
