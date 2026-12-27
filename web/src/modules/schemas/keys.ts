/** Name of a property in the data, made from the one shown to people. */
export function keyFor(label: string, taken: string[]): string {
  const plain = label
    .normalize("NFD")
    .replace(/\p{Mn}/gu, "")
    .toLowerCase()
    .replace(/œ/g, "oe")
    .replace(/æ/g, "ae")
    .replace(/[^a-z0-9]+/g, "_")
    .slice(0, 50)
    .replace(/^_+|_+$/g, "");
  const base = /^[a-z]/.test(plain) ? plain : `p_${plain}`.replace(/_$/, "");
  let key = base;
  for (let n = 2; taken.includes(key); n++) key = `${base}_${n}`;
  return key;
}
