/** Pages of ten, where the screens are around the records that the server gives. */

export const SIZE = 10;

/** How many records to leave out and to ask for. `first`: how many screens come before them. */
export function recordsOf(page: number, first: number): { skip: number; take: number } {
  const start = page * SIZE;
  return {
    skip: Math.max(0, start - first),
    take: Math.min(SIZE, Math.max(0, start + SIZE - first)),
  };
}

/** The screens of a page: those before the records, and those after the last one. */
export function screensOf<Screen>(
  page: number,
  { first, last }: { first: Screen[]; last: Screen[] },
  /** How many records there are. `null` as long as it is not known. */
  records: number | null,
): { before: Screen[]; after: Screen[] } {
  const start = page * SIZE;
  const from = start - first.length - (records ?? 0);
  return {
    before: first.slice(start, start + SIZE),
    after: records === null ? [] : last.slice(Math.max(0, from), Math.max(0, from + SIZE)),
  };
}

/** The numbers to choose among: the page shown, and those around it. Pages count from 0. */
export function pagesAround(page: number, count: number, most = 5): number[] {
  const start = Math.max(0, Math.min(page - Math.floor(most / 2), count - most));
  return Array.from({ length: Math.min(most, count) }, (_, index) => start + index);
}
