/**
 * The spaces of French that a line never ends at: inside « », and before « : », « ; »,
 * « ! » and « ? ». The texts are written with plain ones, and `load` gives them all this
 * way, with the names that they quote. Only what is shown: nothing typed goes through here.
 */
export const bound = (text: string) =>
  text.replace(/« /g, "«\u00a0").replace(/ (?=[»:;!?])/g, "\u00a0");

/** The same texts, where whatever is said has its spaces bound. */
export function allBound<Texts>(texts: Texts): Texts {
  if (typeof texts === "string") return bound(texts) as Texts;
  if (typeof texts === "function") {
    return ((...given: unknown[]) => allBound(texts(...given))) as Texts;
  }
  if (Array.isArray(texts)) return texts.map(allBound) as Texts;
  // An element of a page, or anything else that is not a mere group of texts, stays.
  if (texts === null || Object.getPrototypeOf(texts) !== Object.prototype) return texts;
  if ("$$typeof" in (texts as object)) return texts;
  return Object.fromEntries(
    Object.entries(texts as object).map(([key, text]) => [key, allBound(text)]),
  ) as Texts;
}
