/** What is written between braces in a text, and what it stands for. */

/** What each variable is called on the screen, in the language of whoever writes. */
type Names = Record<string, string>;

const swap = (text: string, pairs: [string, string][]) => {
  const other = new Map(pairs.map(([from, to]) => [`{${from}}`, `{${to}}`]));
  return text.replace(/\{[^{}]*\}/g, (found) => other.get(found) ?? found);
};

/** `{company}` is shown as `{Société}`. */
export const withNames = (text: string, names: Names) => swap(text, Object.entries(names));

/** The other way round: what the server keeps does not depend on the screen. */
export const withKeys = (text: string, names: Names) =>
  swap(
    text,
    Object.entries(names).map(([key, name]) => [name, key]),
  );
