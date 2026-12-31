import type { Labels } from "../../../api/types/Labels.ts";
import type { WidgetObject } from "../../../api/types/WidgetObject.ts";
import { named } from "../../../i18n/names.ts";

/** Named after its data until someone finds better. Only people know what a button says. */
export function titleOf(
  { names, one }: Pick<WidgetObject, "names" | "one">,
  many: boolean,
  languages: (keyof Labels)[],
  isButton = false,
): Labels {
  if (isButton) return {};
  const known = many ? names : one;
  const labels = Object.fromEntries(
    languages.flatMap((language) => (known[language] ? [[language, known[language]]] : [])),
  );
  return { [languages[0]!]: named(known), ...labels };
}
