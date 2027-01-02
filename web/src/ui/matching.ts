/** Finds what someone looks for in a text. */

export const plain = (text: string) =>
  text.normalize("NFD").replace(/\p{Mn}/gu, "").trim().toLocaleLowerCase();

/** Where a text has what is searched, whatever the accents and the case. `null` if nowhere. */
export function matchIn(label: string, search: string): [start: number, end: number] | null {
  const letters = [...label];
  const wanted = plain(search);
  if (!wanted) return null;
  const plains = letters.map((letter) => plain(letter) || letter);
  for (let start = 0; start < letters.length; start++) {
    let text = "";
    for (let end = start; end < letters.length && text.length < wanted.length; end++) {
      text += plains[end];
      if (text === wanted) return [start, end + 1];
    }
  }
  return null;
}
