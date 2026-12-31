import { readdirSync, readFileSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { expect, test } from "vitest";

const GRID = import.meta.dirname;
const SOURCES = resolve(GRID, "..");
const ENTRY = join(GRID, "index.ts");

const inside = (file: string) => !relative(GRID, file).startsWith("..");

/** What a script or a style asks for. */
function importsOf(text: string): string[] {
  const asked = /(?:\bfrom\s*|\bimport\s*\(?\s*|@import\s+(?:url\(\s*)?|\burl\(\s*)["']([^"']+)["']/g;
  return [...text.matchAll(asked)].map(([, name]) => name!);
}

const imports = readdirSync(SOURCES, { recursive: true, encoding: "utf8" })
  .filter((name) => /\.(tsx?|css)$/.test(name))
  .map((name) => join(SOURCES, name))
  // Its examples below are not imports.
  .filter((file) => file !== import.meta.filename)
  .flatMap((file) => importsOf(readFileSync(file, "utf8")).map((name) => ({ file, name })));

const told = ({ file, name }: { file: string; name: string }) =>
  `${relative(SOURCES, file)} → ${name}`;

test("every way to import is seen", () => {
  const text = `import a from "a"; import "b"; export { c } from 'c'; import("d");
    @import "e"; @import url("f");`;
  expect(importsOf(text)).toEqual(["a", "b", "c", "d", "e", "f"]);
});

test("the grid needs nothing but React", () => {
  const own = imports.filter(({ file }) => inside(file));
  expect(own.length).toBeGreaterThan(0);
  const refused = own.filter(({ file, name }) => {
    if (name.startsWith(".")) return !inside(resolve(dirname(file), name));
    if (name === "react") return false;
    return !(file.endsWith(".test.ts") && /^(vitest|node:.*|react-dom\/server)$/.test(name));
  });
  expect(refused.map(told)).toEqual([]);
});

test("the CRM only uses the entry point of the grid", () => {
  const refused = imports.filter(({ file, name }) => {
    if (inside(file) || !name.startsWith(".")) return false;
    const target = resolve(dirname(file), name);
    return inside(target) && target !== ENTRY;
  });
  expect(refused.map(told)).toEqual([]);
});
