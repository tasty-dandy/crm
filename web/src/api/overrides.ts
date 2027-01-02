/**
 * Goes on in spite of the rules of the company that refused something, by saying why. Any change
 * can be refused: this is done once, for all the screens.
 */
import { ApiError, isRefused } from "./error.ts";

interface Insisted {
  method: string;
  path: string;
  why: string;
}

/** What the change being asked again was told to go on with. Each serves once. */
let insisted: Insisted[] = [];

/** What a change was already told, when something else in it is then refused. */
const told = new WeakMap<object, Insisted[]>();

/** Why this call goes on in spite of a rule. Only the one that was refused does. */
export function whyIn(method: string, path: string): string | undefined {
  const found = insisted.find((one) => one.method === method && one.path === path);
  insisted = insisted.filter((one) => one !== found);
  return found?.why;
}

/**
 * Lets someone ask the same again, if the rules that refused it say that they can. `change`: what
 * was refused, the same one each time that it is asked again.
 */
export function refusedOnce(error: unknown, change: object, again: () => Promise<unknown>) {
  if (!(error instanceof ApiError) || !isRefused(error, "refused_by_rules")) return;
  const { call, reason } = error;
  if (!call || reason?.reason !== "refused_by_rules" || !reason.may_override) return;
  error.insist = (why) => {
    const all = [...(told.get(change) ?? []), { ...call, why }];
    told.set(change, all);
    insisted = all;
    // What refuses it again is told where it was.
    void again()
      .catch(() => undefined)
      .finally(() => {
        insisted = [];
      });
  };
}
