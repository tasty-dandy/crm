/** The lines of a grid, as the server tells them: a program is asked for the same. */
import type { ActionForm } from "../../../api/types/ActionForm.ts";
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
  const entered = {
    ...described,
    readOnly: one.read_only || locked,
    ...(one.required && { required: true }),
    ...(help && !locked && { help }),
  };
  if (one.kind === "choice") {
    const choices = one.choices.map(({ value, names }) => ({ value, label: named(names) }));
    return { ...entered, type: "choice", choices };
  }
  if (one.kind === "yes_no") return { ...entered, type: "boolean" };
  return { ...entered, type: "text", ...(one.kind === "long_text" && { multiline: true }) };
}

/** The group with this key, if the form has it. */
export const groupsIn = ({ groups }: ActionForm, key: string): Group[] =>
  groups.filter((one) => one.key === key).map(groupOf);

export const groupOf = ({ key, names, help }: ParameterGroup): Group => ({
  key,
  label: ownName(names),
  ...(help && { help: ownName(help) }),
});
