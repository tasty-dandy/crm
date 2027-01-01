/** What the scripts of this folder share. They run where the packages are installed. */
import { createRequire } from "node:module";
import { pathToFileURL } from "node:url";

export const require = createRequire(pathToFileURL(`${process.cwd()}/`));
const { iso31661 } = await import(pathToFileURL(require.resolve("iso-3166")).href);

/** Those of the screens. */
export const LANGUAGES = ["fr", "en", "es", "de", "it"];

// Kosovo has no ISO code yet: XK and XKX are those of the European Union.
export const countries = [
  ...iso31661.map(({ alpha2, alpha3 }) => [alpha2, alpha3]),
  ["XK", "XKX"],
].sort();

/** In every language. English fills what the others do not name yet. */
export function named(all, code, otherwise) {
  const english = all.find(([language]) => language === "en")[1][code] ?? otherwise;
  if (!english) throw new Error(`no name for ${code}`);
  return Object.fromEntries(all.map(([language, names]) => [language, names[code] ?? english]));
}

export const text = (value) => `'${String(value).replaceAll("'", "''")}'`;
export const json = (value) => text(JSON.stringify(value));
export const insert = (table, columns, rows) =>
  console.log(`INSERT INTO ${table} (${columns}) VALUES\n${rows.map((r) => `(${r.join(", ")})`).join(",\n")};\n`);
