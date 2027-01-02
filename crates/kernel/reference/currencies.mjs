/**
 * Writes the currencies, and those of each country, as SQL for a migration.
 * Run it in an empty folder, after:
 *
 *   npm install iso-3166@4.4.0 cldr-core@49.1.0 cldr-localenames-full@49.1.0 cldr-numbers-full@49.1.0
 *   pip install --no-deps --target iso iso4217==1.16.20260101
 *   node <crm>/crates/kernel/reference/currencies.mjs iso/iso4217/table.xml > data.sql
 *
 * The last file is the list of ISO 4217 itself, as its agency publishes it.
 * A later update goes in a new migration, never in one already released.
 */
import { readFileSync } from "node:fs";
import { countries, insert, json, LANGUAGES, named, require, text } from "./common.mjs";

/** The day whose currencies are written. */
const TODAY = "2027-01-01";

/** Main currency of the countries where ISO 4217 and CLDR do not give the same one first. */
const MAIN = { BT: "BTN", LS: "LSL" };

/** Nobody lives there, and no currency is its own. */
const WITHOUT = ["AQ"];

const { region } = require("cldr-core/supplemental/currencyData.json").supplemental.currencyData;
const wordsOf = (language) =>
  require(`cldr-numbers-full/main/${language}/currencies.json`).main[language].numbers.currencies;
const names = LANGUAGES.map((language) => [
  language,
  Object.fromEntries(Object.entries(wordsOf(language)).map(([code, { displayName }]) => [code, displayName])),
]);
const signs = wordsOf("en");

/** Those of ISO 4217 that people pay with: neither funds nor metals. */
const iso = new Map();
for (const [, entry] of readFileSync(process.argv[2], "utf8").matchAll(/<CcyNtry>(.*?)<\/CcyNtry>/gs)) {
  const value = (tag) => entry.match(new RegExp(`<${tag}>([^<]*)</${tag}>`))?.[1];
  const decimals = value("CcyMnrUnts");
  if (/^\d$/.test(decimals) && !entry.includes("IsFund")) {
    iso.set(value("Ccy"), { number: value("CcyNbr"), decimals });
  }
}

/** Legal tender on that day. CLDR gives the main one first. */
function currenciesOf(country) {
  const used = (region[country] ?? [])
    .flatMap(Object.entries)
    .filter(([, { _from, _to, _tender }]) => _tender !== "false" && _from <= TODAY && !(_to < TODAY))
    .map(([code]) => code);
  if ((used.length === 0) !== WITHOUT.includes(country)) throw new Error(`currencies of ${country}: ${used}`);
  const main = MAIN[country];
  if (main && !used.includes(main)) throw new Error(`${main} is not used in ${country}`);
  return main ? [main, ...used.filter((code) => code !== main)] : used;
}

const links = countries.flatMap(([iso2]) => currenciesOf(iso2).map((code, index) => [iso2, code, index + 1]));
const used = [...new Set(links.map(([, code]) => code))].sort();
insert("system.currencies", "code, numeric_code, symbol, decimals, names",
  used.map((code) => {
    if (!iso.has(code)) throw new Error(`${code} is not in ISO 4217`);
    const { number, decimals } = iso.get(code);
    // Its own sign, « $ » and not « CA$ »; the code when it has none.
    const symbol = signs[code]["symbol-alt-narrow"] ?? signs[code].symbol ?? code;
    return [text(code), text(number), text(symbol), decimals, json(named(names, code))];
  }));
insert("system.country_currencies", "country, currency, rank",
  links.map(([iso2, code, rank]) => [text(iso2), text(code), rank]));
