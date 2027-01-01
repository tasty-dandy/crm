/** The lines of a grid, as the server tells them: a program is asked for the same. */
import type { Parameter } from "../../../api/types/Parameter.ts";
import type { ParameterGroup } from "../../../api/types/ParameterGroup.ts";
import { culture, languageOf } from "../../../i18n/index.ts";
import { textOf } from "../../../i18n/messages.ts";
import { named, ownName } from "../../../i18n/names.ts";
import type { Reason } from "../../../i18n/words.ts";
import type { Group, Property } from "../../../property-grid/index.ts";

/** `locked`: nothing can be changed, and nothing tells how to. */
export function propertyOf(one: Parameter, locked = false): Property {
  const { key, group } = one;
  const described = { key, group, label: named(one.names) };
  const refused = one.off && textOf(one.off as Reason);
  // Not told in every language.
  const help = refused ?? one.help?.[languageOf(culture)];
  if (one.kind === "check") {
    return {
      ...described,
      type: "check",
      detail: one.detail.map(named).join(", "),
      ...(one.off && { disabled: true }),
      ...(help && { help }),
    };
  }
  return {
    ...described,
    type: "text",
    readOnly: one.read_only || locked,
    ...(one.kind === "long_text" && { multiline: true }),
    ...(one.required && { required: true }),
    ...(help && !locked && { help }),
  };
}

export const groupOf = ({ key, names, help }: ParameterGroup): Group => ({
  key,
  label: ownName(names),
  ...(help && { help: ownName(help) }),
});
