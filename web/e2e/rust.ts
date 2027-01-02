/** The file of a service in Rust, as `cargo crm` makes one: what it tells of itself, and one answer. */

const text = (value: string) => [...Buffer.from(value, "utf8")];

/** A number as these files have them. */
function signed(value: bigint): number[] {
  const byte = Number(value & 0x7fn);
  const rest = value >> 7n;
  const last = (rest === 0n && byte < 64) || (rest === -1n && byte >= 64);
  return last ? [byte] : [byte | 128, ...signed(rest)];
}
function unsigned(value: number): number[] {
  return value < 128 ? [value] : [(value & 127) | 128, ...unsigned(value >>> 7)];
}
const sized = (bytes: number[]) => [...unsigned(bytes.length), ...bytes];
const all = (parts: number[][]) => [...unsigned(parts.length), ...parts.flat()];
const section = (id: number, parts: number[][]) => [id, ...sized(all(parts))];

const [I32, I64] = [0x7f, 0x7e];
const [DESCRIPTION, ANSWER, GIVEN] = [1024, 32768, 49152];

export function rustFile(description: unknown, answer: unknown): Buffer {
  const [told, answered] = [text(JSON.stringify(description)), text(JSON.stringify(answer))];
  /** Where a text is, and its length. */
  const place = (at: number, { length }: number[]) => [0x42, ...signed((BigInt(at) << 32n) | BigInt(length))];
  const type = (takes: number[], gives: number) => [0x60, ...sized(takes), 1, gives];
  const body = (code: number[]) => sized([0, ...code, 0x0b]);
  const exported = (name: string, kind: number, index: number) => [...sized(text(name)), kind, index];
  const data = (at: number, bytes: number[]) => [0, 0x41, ...signed(BigInt(at)), 0x0b, ...sized(bytes)];
  return Buffer.from([
    0, 0x61, 0x73, 0x6d, 1, 0, 0, 0,
    ...section(1, [type([I32], I32), type([], I64), type([I32, I32], I64)]),
    ...section(3, [[0], [1], [2]]),
    ...section(5, [[0, 1]]),
    ...section(7, [
      exported("memory", 2, 0),
      exported("crm_alloc", 0, 0),
      exported("crm_describe", 0, 1),
      exported("crm_call", 0, 2),
    ]),
    ...section(10, [
      body([0x41, ...signed(BigInt(GIVEN))]),
      body(place(DESCRIPTION, told)),
      body(place(ANSWER, answered)),
    ]),
    ...section(11, [data(DESCRIPTION, told), data(ANSWER, answered)]),
  ]);
}
