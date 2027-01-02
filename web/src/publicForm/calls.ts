/** What the page of a public form asks of the server: two calls, without any session. */
import type { PublicAnswers } from "../api/types/PublicAnswers.ts";
import type { PublicForm } from "../api/types/PublicForm.ts";
import type { Reason } from "../i18n/words.ts";

/** What is wrong with each answer, by question. `consent` is not one. */
export type Faults = Record<string, Reason>;

export type Problem = "unknown" | "closed" | "expired" | "tooMany" | "tooLarge" | "down";

export class Refusal extends Error {
  readonly problem: Problem | "wrong";
  readonly faults: Faults;

  constructor(problem: Problem | "wrong", faults: Faults = {}) {
    super(problem);
    this.problem = problem;
    this.faults = faults;
  }
}

/** A connection that hangs is told like one that is cut. */
const LASTS = 30_000;

async function answered<T>(response: Promise<Response>): Promise<T> {
  const got = await response.catch(() => {
    throw new Refusal("down");
  });
  const body = await got.json().catch(() => null);
  if (got.ok && body) return body as T;
  const error = (body as { error?: { code?: string; fields?: Faults } } | null)?.error;
  if (got.status === 422 && error?.fields) throw new Refusal("wrong", error.fields);
  if (got.status === 404) throw new Refusal("unknown");
  if (got.status === 409) throw new Refusal(error?.code === "expired" ? "expired" : "closed");
  if (got.status === 413) throw new Refusal("tooLarge");
  if (got.status === 429) throw new Refusal("tooMany");
  throw new Refusal("down");
}

const addressOf = (token: string) => `/api/incoming/public_forms/${encodeURIComponent(token)}`;

/** Nothing of the browser goes along. */
const alone = () =>
  ({ credentials: "omit", cache: "no-store", signal: AbortSignal.timeout(LASTS) }) as const;

export const readForm = (token: string) => answered<PublicForm>(fetch(addressOf(token), alone()));

export const sendAnswers = (token: string, answers: PublicAnswers) =>
  answered<{ sent: true }>(
    fetch(addressOf(token), {
      ...alone(),
      headers: { "content-type": "application/json" },
      body: JSON.stringify(answers),
      method: "POST",
    }),
  );
