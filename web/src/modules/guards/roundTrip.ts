/**
 * Someone choosing a guard in another setting can make one on the way: the page of guards then
 * leads back there, with the new one. Where to go is in the address, so that it outlives a reload.
 */
export interface RoundTrip {
  /** Type of record that the guard has to be about. */
  object: string;
  /** Type of the other record that the setting gives, if it gives one. */
  other: string | null;
  /** What it can be about instead. */
  also?: string[];
  /** Where it was asked for, inside the tenant. */
  back: string;
  /** Name of this place. */
  from: string;
}

/** What the page that asked for a guard finds in the state of its address. */
export interface Returned {
  /** Key of the guard to choose. */
  guard?: string;
}

/** Address of the page that makes a guard, then leads back. */
export const newGuardPath = (trip: RoundTrip) => `objets/guards/nouveau?${queryOf(trip)}`;

/** The same for the page of a guard. */
export const guardPath = (id: string, trip: RoundTrip) => `objets/guards/${id}?${queryOf(trip)}`;

function queryOf({ object, other, also, back, from }: RoundTrip) {
  const query = new URLSearchParams({ pour: object, retour: back, depuis: from });
  if (other) query.set("autre", other);
  for (const one of also ?? []) query.append("ou", one);
  return query;
}

/** `null` for someone who comes from the list of guards. */
export function roundTripOf(params: URLSearchParams): RoundTrip | null {
  const [object, back, from] = ["pour", "retour", "depuis"].map((name) => params.get(name));
  if (!object || !back || !from || !isInside(back)) return null;
  const also = params.getAll("ou");
  return { object, other: params.get("autre"), ...(also.length > 0 && { also }), back, from };
}

/** Only inside the tenant: a link made by someone else leads nowhere else. */
export const isInside = (address: string) => /^[a-z0-9]/i.test(address) && !address.includes(":");
