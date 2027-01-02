import type { ScreenModule } from "../module.ts";

const ID = /^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/;

/** The record whose page is at this address, whatever its type. */
export function opening(address: string, modules: ScreenModule[]) {
  const cut = address.lastIndexOf("/");
  const [list, id] = [address.slice(0, cut), address.slice(cut + 1)];
  if (!ID.test(id)) return null;
  for (const { objects } of modules) {
    for (const [object, look] of Object.entries(objects ?? {})) {
      if (look.list === list && look.path?.(id) === address) return { object, id };
    }
  }
  return null;
}
