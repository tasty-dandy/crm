/**
 * Writes the countries, languages and cultures of the reference as SQL, for a
 * migration. Run it in an empty folder, after:
 *
 *   npm install iso-3166@4.4.0 windows-locale@2.0.0 cldr-core@49.1.0 cldr-localenames-full@49.1.0
 *   node <crm>/crates/kernel/reference/countries.mjs > data.sql
 *
 * A later update goes in a new migration, never in one already released.
 */
import { countries, insert, json, LANGUAGES, named, require, text } from "./common.mjs";

const windows = Object.values(require("windows-locale"));
const available = require("cldr-core/availableLocales.json").availableLocales.full;
const { defaultContent } = require("cldr-core/defaultContent.json");

const namesOf = (what) =>
  LANGUAGES.map((language) => {
    const file = require(`cldr-localenames-full/main/${language}/${what}.json`);
    return [language, file.main[language].localeDisplayNames[what]];
  });
const territories = namesOf("territories");
const languages = namesOf("languages");

const englishNames = languages.find(([language]) => language === "en")[1];

const known = new Set(countries.map(([iso2]) => iso2));

/** The same for `zh-CN` and `zh-Hans-CN`. */
const identity = (tag) => new Intl.Locale(tag).maximize().toString();
/** Alphabets that nobody works in: Deseret and Shavian. */
const curious = (locale) => ["Dsrt", "Shaw"].includes(locale.script);

const cultures = new Map();
function add(tag, lcid, otherwise) {
  const locale = new Intl.Locale(tag);
  if (!known.has(locale.region) || curious(locale) || tag.endsWith("-POSIX")) return;
  // Languages that Unicode has only begun to describe.
  if (!englishNames[locale.language] && !otherwise) return;
  const id = identity(tag);
  if (!cultures.has(id)) {
    cultures.set(id, { tag, country: locale.region, language: tag.split("-")[0], lcid, otherwise });
  }
}
// The names of Microsoft first, for those that have an LCID. It gives a
// placeholder, whose language is 0, to those that have none.
const tags = windows.filter(({ tag }) => !tag.includes("_") && tag.includes("-"));
const hasLcid = ({ id }) => (id & 0x3ff) !== 0;
for (const { tag, id, language } of tags.filter(hasLcid)) add(tag, id, language);
for (const tag of [...available, ...defaultContent]) add(tag, null);

const sorted = [...cultures.values()].sort((a, b) => (a.tag < b.tag ? -1 : 1));
const spoken = new Map();
for (const { language, otherwise } of sorted) {
  if (!spoken.has(language)) spoken.set(language, named(languages, language, otherwise));
}
insert("system.countries", "iso2, iso3, names",
  countries.map(([iso2, iso3]) => [text(iso2), text(iso3), json(named(territories, iso2))]));
insert("system.languages", "code, names", [...spoken].map(([code, names]) => [text(code), json(names)]));
insert("system.cultures", "tag, country, language, lcid",
  sorted.map(({ tag, country, language, lcid }) => [text(tag), text(country), text(language), lcid ?? "NULL"]));
