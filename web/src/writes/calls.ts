/** Finds the calls of the screens that change something on the server, in their sources. */

/** What follows, until the end of this argument. */
function argument(text: string): string {
  let depth = 0;
  for (let at = 0; at < text.length; at++) {
    const letter = text[at]!;
    if ("([{".includes(letter)) depth++;
    else if (")]}".includes(letter) && depth-- === 0) return text.slice(0, at);
    else if ((letter === "," || letter === ";") && depth === 0) return text.slice(0, at);
  }
  return text;
}

/**
 * « PUT `/teams/${team.id}` » for each one that is not made with `perform`. Also seen when the
 * method is given another way than to `api`: nothing is missed, if it means listing a few more.
 */
export function callsOf(text: string): string[] {
  return [...text.matchAll(/(["'`])(POST|PUT|PATCH|DELETE)\1/g)].flatMap(
    ({ index, 0: quoted, 2: method }) => {
      if (/\bperform\s*(<[^()]*>)?\(\s*[\w.!]+,\s*$/.test(text.slice(0, index))) return [];
      const after = text.slice(index + quoted.length);
      // A list of methods, not a call.
      if (/^(\]|,\s*["'`](POST|PUT|PATCH|DELETE)["'`])/.test(after)) return [];
      const address = after.startsWith(",") ? argument(after.slice(1)) : "";
      return [`${method} ${address.replace(/\s+/g, " ").trim()}`.trim()];
    },
  );
}
