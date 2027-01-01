/**
 * Where each column that is wanted is among those that were read. What is read comes a little after
 * a change: until then, the former values are under their own names. `-1`: not read yet.
 */
export function columnOrder(wanted: string[], read: string[]): number[] {
  const left = new Set(read.keys());
  const order = wanted.map((name) => {
    const found = [...left].find((index) => read[index] === name) ?? -1;
    left.delete(found);
    return found;
  });
  // Some have no name of their own, such as a calculation.
  return wanted.length === read.length
    ? order.map((found, index) => (found === -1 && left.has(index) ? index : found))
    : order;
}
