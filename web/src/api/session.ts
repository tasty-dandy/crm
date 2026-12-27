import { useSyncExternalStore } from "react";

const KEY = "crm.session";
const listeners = new Set<() => void>();

// Signing in or out in one tab applies to the others.
onOtherTab(notify);

function notify() {
  for (const listener of listeners) listener();
}

/** Calls back when another tab signed in or out. */
export function onOtherTab(listener: () => void) {
  window.addEventListener("storage", (event) => {
    if (event.key === KEY || event.key === null) listener();
  });
}

export function currentToken(): string | null {
  return localStorage.getItem(KEY);
}

export function openSession(token: string) {
  localStorage.setItem(KEY, token);
  notify();
}

export function signOut() {
  localStorage.removeItem(KEY);
  notify();
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function useToken(): string | null {
  return useSyncExternalStore(subscribe, currentToken);
}
