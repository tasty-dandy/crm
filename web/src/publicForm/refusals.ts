import { CULTURES } from "../api/types/catalogue.ts";
import type { Language } from "../api/types/Language.ts";
import type { Faults } from "./calls.ts";
import { texts } from "./texts.ts";

/**
 * Why each answer is refused, in the words of the CRM. They are only loaded for those that this
 * page does not have, which few visitors ever need.
 */
export async function told(faults: Faults, language: Language): Promise<Record<string, string>> {
  const words = texts[language];
  const all = Object.entries(faults).map(([field, reason]) => {
    const isLacking = reason.reason === "required";
    const why = isLacking ? (field === "consent" ? words.mustAgree : words.required) : null;
    return { field, reason, why };
  });
  if (all.some(({ why }) => why === null)) {
    try {
      const [{ languageOf, load }, { textOf }] = await Promise.all([
        import("../i18n/index.ts"),
        import("../i18n/messages.ts"),
      ]);
      await load(CULTURES.find((culture) => languageOf(culture) === language)!);
      for (const one of all) one.why ??= textOf(one.reason);
    } catch {
      // The connection is lost: that something is wrong is told all the same.
    }
  }
  return Object.fromEntries(all.map(({ field, why }) => [field, why ?? words.wrong]));
}
