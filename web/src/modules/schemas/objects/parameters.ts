/** The lines of a grid, as the server tells them: a program is asked for the same. */
import type { ActionForm } from "../../../api/types/ActionForm.ts";
import type { Parameter } from "../../../api/types/Parameter.ts";
import type { ParameterGroup } from "../../../api/types/ParameterGroup.ts";
import { culture, languageOf } from "../../../i18n/index.ts";
import { textOf } from "../../../i18n/messages.ts";
import { named, ownName } from "../../../i18n/names.ts";
import type { Reason } from "../../../i18n/words.ts";
import type { Group, Property, Value } from "../../../property-grid/index.ts";

/** Whether it is asked, with these values for the others. */
export const isAsked = ({ when }: Parameter, values: Record<string, Value>) =>
  when.every((one) => {
    const value = values[one.key];
    // Nothing is no other value.
    if (one.except && (value === undefined || value === null || value === "")) return false;
    return one.values.includes(String(value)) !== one.except;
  });

/** `locked`: nothing can be changed, and nothing tells how to. `value`: the one shown. */
export function propertyOf(one: Parameter, locked = false, value?: Value): Property {
  const { key, group } = one;
  const described = { key, group, label: named(one.names) };
  const refused = one.off && textOf(one.off as Reason);
  // Not told in every language.
  const chosen = one.choices.find((choice) => choice.value === value)?.help;
  const help = refused ?? (chosen ?? one.help)?.[languageOf(culture)];
  if (one.kind === "check") {
    return {
      ...described,
      type: "check",
      detail: one.detail.map(named).join(", "),
      ...((one.off !== null || one.read_only || locked) && { disabled: true }),
      ...(help && !locked && { help }),
    };
  }
  const entered = {
    ...described,
    readOnly: one.read_only || one.off !== null || locked,
    ...(one.required && { required: true }),
    ...(help && !locked && { help }),
  };
  if (one.kind === "choice") {
    const choices = one.choices.map(({ value, names, group: under }) => ({
      value,
      label: named(names),
      ...(under && { group: named(under) }),
    }));
    return { ...entered, type: "choice", choices };
  }
  if (one.kind === "number" || one.kind === "date") return { ...entered, type: one.kind };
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
