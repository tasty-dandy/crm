import type { OwnModule } from "../../api/types/OwnModule.ts";
import type { Structure } from "../../api/types/Structure.ts";
import type { WidgetComponent } from "../../api/types/WidgetComponent.ts";

/** Key of the block that an object is a part of: its widgets are shown there. */
export const blockOf = ({ tables, blocks }: Structure, object: string): string | undefined =>
  tables.find((table) => table.kind === "object" && table.object === object)?.block ??
  // The base one, for what belongs to no block that can be seen.
  blocks[0]?.key;

interface Modules {
  structure: Structure;
  /** Those that the tenant made. */
  modules: Pick<OwnModule, "key" | "needs">[];
}

/** Whether a module only uses what is its own, or of a module that it says it needs. */
export const reaches = ({ modules }: Pick<Modules, "modules">, module: string, other: string) =>
  module === other ||
  (modules.find(({ key }) => key === module)?.needs.includes(other) ?? false);

/** Whether an object is of the program, not of a module that the tenant made. */
export const isOfProgram = ({ modules, structure }: Modules, object: string) =>
  modules.every(({ key }) => key !== blockOf(structure, object));

/**
 * Whether a widget about an object can have a form: `reach.rs` on the server. The program needs
 * nothing: on its objects, the module of the form is the one that has to need the other.
 */
export function formSuits(
  data: Modules,
  { form }: Pick<WidgetComponent, "form">,
  object: string,
): boolean {
  if (!form) return true;
  const block = blockOf(data.structure, object) ?? "";
  return isOfProgram(data, object)
    ? reaches(data, form.module, block)
    : reaches(data, block, form.module);
}
