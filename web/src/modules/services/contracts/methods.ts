/** What a contract tells of its methods, in words. */
import type { ContractAccess } from "../../../api/types/ContractAccess.ts";
import type { ExternalMethodRow } from "../../../api/types/ExternalMethodRow.ts";
import { t } from "../../../i18n/index.ts";

const plain = (text: string) =>
  text
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase();

/** Those that have each word that someone typed: in their address, or in what they do. */
export function matching(methods: ExternalMethodRow[], search: string): ExternalMethodRow[] {
  const words = plain(search).split(/\s+/).filter(Boolean);
  return methods.filter(({ key, summary }) => {
    const text = plain(`${key} ${summary ?? ""}`);
    return words.every((word) => text.includes(word));
  });
}

/** « Jeton dans l'en-tête Authorization (facultatif) ». */
export function accessOf({ place, optional }: ContractAccess): string {
  const texts = t.contracts;
  const told =
    place.place === "bearer" || place.place === "basic"
      ? texts.accesses[place.place]
      : texts.accesses[place.place](place.name);
  return optional ? texts.optionalAccess(told) : told;
}
