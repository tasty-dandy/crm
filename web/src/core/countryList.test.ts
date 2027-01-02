import { expect, test } from "vitest";
import type { Country } from "../api/types/Country.ts";
import type { Currency } from "../api/types/Currency.ts";
import { countryOptions, searchCountries, searchCurrencies } from "./countryList.ts";

const country = (iso2: string, iso3: string, fr: string, currencies: string[], cultures: Country["cultures"] = []) => ({
  iso2,
  iso3,
  names: { fr },
  cultures,
  currencies,
  has_holidays: true,
});
const COUNTRIES: Country[] = [
  country("CH", "CHE", "Suisse", ["CHF"], [
    { tag: "de-CH", language: "de", lcid: 2055 },
    { tag: "gsw-CH", language: "gsw", lcid: null },
  ]),
  country("DE", "DEU", "Allemagne", ["EUR"], [{ tag: "de-DE", language: "de", lcid: 1031 }]),
  country("EE", "EST", "Estonie", ["EUR"]),
  country("US", "USA", "États-Unis", ["USD"]),
  country("EC", "ECU", "Équateur", ["USD"]),
  country("AQ", "ATA", "Antarctique", []),
];
const LANGUAGES = new Map([
  ["de", "allemand"],
  ["gsw", "suisse allemand"],
]);
const CURRENCIES = new Map([
  ["CHF", "franc suisse"],
  ["EUR", "euro"],
  ["USD", "dollar des États-Unis"],
]);
const found = (search: string) =>
  searchCountries(COUNTRIES, LANGUAGES, CURRENCIES, search).map(({ iso2 }) => iso2);

test("countries are found by name, code, culture, language and LCID", () => {
  expect(found(" ")).toHaveLength(6);
  expect(found("etats")).toEqual(["US", "EC"]);
  expect(found("che")).toEqual(["CH"]);
  expect(found("de-ch")).toEqual(["CH"]);
  expect(found("Allemand")).toEqual(["CH", "DE"]);
  expect(found("de")).toEqual(["DE", "CH", "US", "EC"]);
  expect(found("2055")).toEqual(["CH"]);
  expect(found("null")).toEqual([]);
});

test("countries are found by currency, the best matches first", () => {
  expect(found("euro")).toEqual(["DE", "EE"]);
  expect(found("EUR")).toEqual(["DE", "EE", "EC"]);
  expect(found("chf")).toEqual(["CH"]);
  expect(found("dollar")).toEqual(["US", "EC"]);
  expect(found("equateur")).toEqual(["EC"]);
  expect(found("unis")).toEqual(["US", "EC"]);
});

test("countries are chosen by name, and an unknown one stays", () => {
  const values = (current: string) => countryOptions(COUNTRIES, current).map(({ value }) => value);
  expect(values("CH")).toEqual(["DE", "AQ", "EC", "EE", "US", "CH"]);
  expect(values("ZZ")).toEqual(["ZZ", "DE", "AQ", "EC", "EE", "US", "CH"]);
});

test("currencies are found by name, code and country, the best matches first", () => {
  const all: Currency[] = [...CURRENCIES].map(([code, fr]) => ({
    code,
    numeric_code: "000",
    symbol: code,
    names: { fr },
    decimals: 2,
  }));
  const codes = (search: string) => searchCurrencies(all, COUNTRIES, search).map(({ code }) => code);
  expect(codes(" ")).toEqual(["USD", "EUR", "CHF"]);
  expect(codes("franc")).toEqual(["CHF"]);
  expect(codes("usd")).toEqual(["USD"]);
  expect(codes("Estonie")).toEqual(["EUR"]);
  expect(codes("equateur")).toEqual(["USD"]);
  // Its own name comes before the countries that use it.
  expect(codes("eu")).toEqual(["EUR", "USD"]);
  expect(codes("yen")).toEqual([]);
});
