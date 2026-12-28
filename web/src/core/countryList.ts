import type { Country } from "../api/types/Country.ts";
import type { SpokenLanguage } from "../api/types/SpokenLanguage.ts";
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

export function languageNames(languages: SpokenLanguage[]): Map<string, string> {
  return new Map(languages.map(({ code, names }) => [code, named(names)]));
}

/** Without accents nor capitals. */
const plain = (text: string) =>
  text.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();

/** By name, ISO code, culture, language or LCID. The country of this very code comes first. */
export function searchCountries(
  countries: Country[],
  languages: Map<string, string>,
  search: string,
): Country[] {
  const wanted = plain(search.trim());
  if (!wanted) return countries;
  const found = countries.filter(({ iso2, iso3, names, cultures }) => {
    // Codes from their start: « ch » is not in every « ...ch... ».
    const codes = [iso2, iso3, ...cultures.flatMap(({ tag, lcid }) => [tag, String(lcid ?? "")])];
    const words = [named(names), ...cultures.map(({ language }) => languages.get(language) ?? "")];
    return (
      codes.some((code) => plain(code).startsWith(wanted)) ||
      words.some((word) => plain(word).includes(wanted))
    );
  });
  const exact = ({ iso2, iso3 }: Country) => [iso2, iso3].some((code) => plain(code) === wanted);
  return [...found.filter(exact), ...found.filter((country) => !exact(country))];
}
