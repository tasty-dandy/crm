import { plain } from "../../core/eventSearch.ts";

/** Whether all that is looked for is somewhere in a text. */
export const isLike = (text: string, search: string) =>
  plain(search)
    .split(/\s+/)
    .every((word) => plain(text).includes(word));
