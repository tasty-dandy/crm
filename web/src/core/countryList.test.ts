import { expect, test } from "vitest";
import type { Country } from "../api/types/Country.ts";
import { countryOptions, searchCountries } from "./countryList.ts";

const country = (iso2: string, iso3: string, fr: string, cultures: Country["cultures"] = []) => ({
  iso2,
  iso3,
  names: { fr },
  cultures,
  has_holidays: true,
});
const COUNTRIES: Country[] = [
  country("CH", "CHE", "Suisse", [
    { tag: "de-CH", language: "de", lcid: 2055 },
    { tag: "gsw-CH", language: "gsw", lcid: null },
  ]),
  country("DE", "DEU", "Allemagne", [{ tag: "de-DE", language: "de", lcid: 1031 }]),
  country("EE", "EST", "Estonie"),
  country("US", "USA", "États-Unis"),
];
const LANGUAGES = new Map([
  ["de", "allemand"],
  ["gsw", "suisse allemand"],
]);

test("countries are found by name, code, culture, language and LCID", () => {
  const found = (search: string) =>
    searchCountries(COUNTRIES, LANGUAGES, search).map(({ iso2 }) => iso2);
  expect(found(" ")).toHaveLength(4);
  expect(found("etats")).toEqual(["US"]);
  expect(found("che")).toEqual(["CH"]);
  expect(found("de-ch")).toEqual(["CH"]);
  expect(found("Allemand")).toEqual(["CH", "DE"]);
  expect(found("de")).toEqual(["DE", "CH"]);
  expect(found("2055")).toEqual(["CH"]);
  expect(found("null")).toEqual([]);
});

test("countries are chosen by name, and an unknown one stays", () => {
  const values = (current: string) => countryOptions(COUNTRIES, current).map(({ value }) => value);
  expect(values("CH")).toEqual(["DE", "EE", "US", "CH"]);
  expect(values("ZZ")).toEqual(["ZZ", "DE", "EE", "US", "CH"]);
});
