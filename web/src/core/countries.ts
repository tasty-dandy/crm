import { queryOptions, useQuery } from "@tanstack/react-query";
import { request } from "../api/client.ts";
import type { Country } from "../api/types/Country.ts";
import type { Currency } from "../api/types/Currency.ts";
import type { Holidays } from "../api/types/Holidays.ts";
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

const currenciesQuery = queryOptions({
  queryKey: ["currencies"],
  queryFn: () => request<Currency[]>("GET", "/reference/currencies"),
  ...FOREVER,
});

export const useCountries = () => useQuery(countriesQuery);
export const useLanguages = () => useQuery(languagesQuery);
export const useCurrencies = () => useQuery(currenciesQuery);
export const useHolidays = (iso2: string, year: number) =>
  useQuery({
    queryKey: ["holidays", iso2, year],
    queryFn: () => request<Holidays>("GET", `/reference/countries/${iso2}/holidays?year=${year}`),
    ...FOREVER,
  });

/** The code itself until the names are there. */
export function useCurrencyName(): (code: string) => string {
  const { data } = useCurrencies();
  return (code) => {
    const currency = data?.find((one) => one.code === code);
    return currency ? named(currency.names) : code;
  };
}

/** The code itself until the names are there. */
export function useCountryName(): (iso2: string) => string {
  const { data } = useCountries();
  return (iso2) => {
    const country = data?.find((country) => country.iso2 === iso2);
    return country ? named(country.names) : iso2;
  };
}
