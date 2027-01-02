import countries from "./countries.json" with { type: "json" };

/** West, south, east, north, in degrees. */
export type Box = [number, number, number, number];

const WORLD: Box = [-170, -55, 180, 75];

/** Where a map opens for someone of this country. It never stops them from going elsewhere. */
export const openedOn = (country: string): Box =>
  ((countries as unknown as Record<string, Box>)[country] ?? WORLD);

/** What someone typed for a latitude or a longitude: « 47,2184 » is a number too. */
export function degrees(typed: string, most: number): number | null | undefined {
  const text = typed.trim().replace(",", ".").replace("−", "-");
  if (text === "") return null;
  const value = Number(text);
  return Number.isFinite(value) && Math.abs(value) <= most ? value : undefined;
}

/** About ten centimetres: what nobody can click better than. */
export const rounded = (value: number) => Math.round(value * 1e6) / 1e6;
