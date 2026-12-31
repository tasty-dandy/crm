/** Where what is archived is shown, and what the server calls it. */
import type { ModuleArchive } from "../../../api/types/ModuleArchive.ts";
import { ARCHIVES } from "./place.ts";

type Which = Pick<ModuleArchive, "kind" | "module" | "object" | "key">;

const joined = (parts: string[]) => parts.map(encodeURIComponent).join("/");

/** Inside the tenant. */
export function pathToArchive({ kind, module, object, key }: Which): string {
  const parts = { module: [], object: ["objets", key], table: ["tables", object ?? "", key] };
  return joined(["objets", ARCHIVES, module, ...parts[kind]]);
}

/** On the server, archived or not. */
export function addressOf({ kind, module, object, key }: Which): string {
  const parts = {
    module: [],
    object: ["objects", key],
    table: ["linked_tables", object ?? "", key],
  };
  return `/schemas/modules/${joined([module, ...parts[kind]])}`;
}

/** The one that an address leads to, without what comes before it. */
export const archiveAt = (archives: ModuleArchive[], rest: string) =>
  archives.find((one) => pathToArchive(one) === joined(["objets", ARCHIVES, ...rest.split("/")]));
