/** A record that someone makes from another one: it is linked to it, then leads back there. */
import { isInside } from "../guards/roundTrip.ts";

interface Link {
  /** Key of the property that leads to the other one, and its id. */
  field: string;
  record: string;
}

export interface Origin {
  /** Page where someone asked for it, inside the tenant. */
  back: string;
  /** `null` when it starts from no record. */
  link: Link | null;
}

/** Page that makes one. */
export const addressFrom = (page: string, { back, link }: Origin) =>
  `${page}?${new URLSearchParams({ ...(link && { lien: link.field, fiche: link.record }), retour: back })}`;

/** `null` for someone who comes from the list. */
export function originOf(params: URLSearchParams): Origin | null {
  const [field, record, back] = ["lien", "fiche", "retour"].map((name) => params.get(name));
  if (!back || !isInside(back)) return null;
  const known = field && record && /^[0-9a-f-]+$/i.test(record);
  return { back, link: known ? { field, record } : null };
}
