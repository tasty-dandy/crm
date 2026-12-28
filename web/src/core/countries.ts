import { queryOptions, useQuery } from "@tanstack/react-query";
import { request } from "../api/client.ts";
import type { Country } from "../api/types/Country.ts";
import type { SpokenLanguage } from "../api/types/SpokenLanguage.ts";
import { named } from "../i18n/names.ts";

// They only change with the program.
const FOREVER = { staleTime: Infinity, gcTime: Infinity };

const countriesQuery = queryOptions({
  queryKey: ["countries"],
  queryFn: () => request<Country[]>("GET", "/reference/countries"),
  ...FOREVER,
});

const languagesQuery = queryOptions({
  queryKey: ["spoken-languages"],
  queryFn: () => request<SpokenLanguage[]>("GET", "/reference/languages"),
  ...FOREVER,
});

export const useCountries = () => useQuery(countriesQuery);
export const useLanguages = () => useQuery(languagesQuery);

/** The code itself until the names are there. */
export function useCountryName(): (iso2: string) => string {
  const { data } = useCountries();
  return (iso2) => {
    const country = data?.find((country) => country.iso2 === iso2);
    return country ? named(country.names) : iso2;
  };
}
