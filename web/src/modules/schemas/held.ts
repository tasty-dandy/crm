/** What a module, an object or a table has, in the middle of a sentence. */
import type { HeldRows } from "../../api/types/HeldRows.ts";
import type { Labels } from "../../api/types/Labels.ts";
import { culture, languageOf, t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { enumeration, number } from "../../i18n/words.ts";

/** German keeps its capitals. */
function inText(labels: Labels): string {
  const name = named(labels);
  return languageOf(culture) === "de" ? name : name.toLocaleLowerCase(culture);
}

/** « 240 opportunités et 612 lignes ». The tables linked to an object only have a plural. */
export const heldText = (held: HeldRows[]) =>
  enumeration(
    held.map(({ labels, one, count }) => {
      if (count !== 1) return `${number(count)} ${inText(labels)}`;
      return one ? `${number(1)} ${inText(one)}` : t.removal.rowsOf(named(labels));
    }),
  );
