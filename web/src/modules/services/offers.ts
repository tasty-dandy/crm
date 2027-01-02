import type { ServiceOffer } from "../../api/types/ServiceOffer.ts";
import { culture } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";

/** Those of the module first, then of the ones that it needs, then of the CRM. */
export function offersOf(offers: ServiceOffer[], module: string | null): ServiceOffer[] {
  const rank = (offer: ServiceOffer) =>
    offer.module === module ? 0 : offer.module === null ? 2 : 1;
  return offers.toSorted(
    (a, b) =>
      rank(a) - rank(b) ||
      (a.module ?? "").localeCompare(b.module ?? "") ||
      named(a.labels).localeCompare(named(b.labels), culture),
  );
}
