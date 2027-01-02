import type { Country } from "../api/types/Country.ts";
import type { Currency } from "../api/types/Currency.ts";
import type { Labels } from "../api/types/Labels.ts";
import { culture } from "../i18n/index.ts";
import { named } from "../i18n/names.ts";

export const sortedByName = (countries: Country[]) =>
  [...countries].sort((a, b) => named(a.names).localeCompare(named(b.names), culture));

/** To choose a country. `current` stays, even unknown: nothing changes unasked. */
export function countryOptions(countries: Country[], current: string) {
  const options = sortedByName(countries).map(({ iso2, names }) => ({
    value: iso2,
    label: named(names),
  }));
  const known = options.some(({ value }) => value === current);
  return known ? options : [{ value: current, label: current }, ...options];
}

/** Names of languages or currencies, by code. */
export function namesByCode(all: { code: string; names: Labels }[]): Map<string, string> {
  return new Map(all.map(({ code, names }) => [code, named(names)]));
}

/** Without accents nor capitals. */
const plain = (text: string) =>
  text.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();

/**
 * By name, ISO code, currency, culture, language or LCID. The country of this
 * very code comes first, then those that use the currency of this code: « EUR »
 * is also in « Équateur ». Then those of this name: many others use the dollar
 * « des États-Unis ».
 */
export function searchCountries(
  countries: Country[],
  languages: Map<string, string>,
  currencies: Map<string, string>,
  search: string,
): Country[] {
  const wanted = plain(search.trim());
  if (!wanted) return countries;
  const found = countries.filter(({ iso2, iso3, names, cultures, currencies: used }) => {
    // Codes from their start: « ch » is not in every « ...ch... ».
    const codes = [
      iso2,
      iso3,
      ...used,
      ...cultures.flatMap(({ tag, lcid }) => [tag, String(lcid ?? "")]),
    ];
    const words = [
      named(names),
      ...used.map((code) => currencies.get(code) ?? ""),
      ...cultures.map(({ language }) => languages.get(language) ?? ""),
    ];
    return (
      codes.some((code) => plain(code).startsWith(wanted)) ||
      words.some((word) => plain(word).includes(wanted))
    );
  });
  const rank = ({ iso2, iso3, names, currencies: used }: Country) => {
    const isWanted = (code: string) => plain(code) === wanted;
    if ([iso2, iso3].some(isWanted)) return 0;
    if (used.some(isWanted)) return 1;
    return plain(named(names)).includes(wanted) ? 2 : 3;
  };
  // The order stays within a rank.
  return found.sort((a, b) => rank(a) - rank(b));
}

/** By name, by code or by country that uses it. That of this very code comes first, then by name. */
export function searchCurrencies(
  currencies: Currency[],
  countries: Country[],
  search: string,
): Currency[] {
  const wanted = plain(search.trim());
  const sorted = [...currencies].sort((a, b) => named(a.names).localeCompare(named(b.names), culture));
  if (!wanted) return sorted;
  const ranked = sorted.map((currency) => {
    const code = plain(currency.code);
    const used = countries.filter((country) => country.currencies.includes(currency.code));
    const rank =
      code === wanted
        ? 0
        : code.startsWith(wanted) || plain(named(currency.names)).includes(wanted)
          ? 1
          : used.some(({ names }) => plain(named(names)).includes(wanted))
            ? 2
            : null;
    return { currency, rank };
  });
  // The order stays within a rank.
  return ranked
    .filter(({ rank }) => rank !== null)
    .sort((a, b) => a.rank! - b.rank!)
    .map(({ currency }) => currency);
}
