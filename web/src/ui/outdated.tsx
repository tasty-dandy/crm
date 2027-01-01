import { LoadFailure } from "./controls.tsx";

const KEY = "crm.reloaded";
/** Reloaded that recently, a page that still misses a screen would only go round in circles. */
const AGAIN = 60_000;

/** Whether the page can be loaded again by itself. Remembers that it was. */
export function mayReload(memory: Pick<Storage, "getItem" | "setItem">, now: number): boolean {
  try {
    if (now - Number(memory.getItem(KEY) ?? 0) < AGAIN) return false;
    memory.setItem(KEY, String(now));
    return true;
  } catch {
    // Nothing can be remembered in this browser.
    return false;
  }
}

/**
 * Instead of a screen whose file is not there: the program has most likely changed since this page
 * was opened. Its address is already that of the screen, so it only has to be loaded again.
 */
export function missingScreen(error: unknown): Promise<{ default: () => React.ReactNode }> {
  if (mayReload(sessionStorage, Date.now())) {
    location.reload();
    // Nothing is told meanwhile.
    return new Promise(() => {});
  }
  const Missing = () => <LoadFailure error={error} retry={() => location.reload()} />;
  return Promise.resolve({ default: Missing });
}
