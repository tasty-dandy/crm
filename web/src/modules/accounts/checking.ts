/** What people type of an address, and what a service makes of it. */
import type { FillProposal } from "../../api/types/FillProposal.ts";
import type { FillView } from "../../api/types/FillView.ts";

export interface Written {
  line1: string;
  postal_code: string;
  city: string;
}

/** Whether the service of the addresses knows those of this country. */
export const knows = (fill: FillView | undefined, country: string) =>
  fill !== undefined && (fill.countries.length === 0 || fill.countries.includes(country));

/** What is looked for: the street first. Without one, nothing is. */
export const searched = ({ line1, postal_code, city }: Written) =>
  line1.trim() &&
  [line1, postal_code, city]
    .map((part) => part.trim())
    .filter(Boolean)
    .join(" ");

/** Without what people write in many ways: case, accents and punctuation. */
const plain = (text: unknown) =>
  String(text ?? "")
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, " ")
    .trim();

/** Whether the service is not sure of a result: the street is there, and not the number. */
export const isUnsure = ({ fields }: FillProposal) => fields["is_verified"] === false;

/** The result that says just what was typed, if there is one. Without a town, nothing is sure. */
export function sameAs(written: Written, found: FillProposal[]): FillProposal | undefined {
  const same = (one: FillProposal) => (key: keyof Written) =>
    plain(one.fields[key]) === plain(written[key]);
  return found.find((one) => {
    const is = same(one);
    return (
      !isUnsure(one) &&
      is("line1") &&
      is("city") &&
      (written.postal_code.trim() === "" || is("postal_code"))
    );
  });
}
