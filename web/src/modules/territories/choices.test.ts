import { expect, test } from "vitest";
import type { ZoneFileProperty } from "../../api/types/ZoneFileProperty.ts";
import { usedAs } from "./choices.ts";

const property = (source: string, kind: ZoneFileProperty["kind"]): ZoneFileProperty => ({
  source,
  kind,
  samples: [],
  filled: 2,
  distinct: true,
});
const found = [property("code", "number"), property("nom", "text"), property("hab", "number")];

test("only one property is the identifier", () => {
  const first = usedAs([], found, "code", "identifier");
  expect(first).toEqual([{ source: "code", name: "code", kind: "text", role: "identifier" }]);
  const then = usedAs(first, found, "nom", "identifier");
  expect(then.map(({ source, role }) => [source, role])).toEqual([
    ["code", "property"],
    ["nom", "identifier"],
  ]);
});

test("what is not kept goes, and what comes back is in the order of the file", () => {
  const all = ["hab", "code"].reduce(
    (columns, source) => usedAs(columns, found, source, "property"),
    usedAs([], found, "nom", "title"),
  );
  expect(all.map(({ source, kind }) => [source, kind])).toEqual([
    ["code", "number"],
    ["nom", "text"],
    ["hab", "number"],
  ]);
  expect(usedAs(all, found, "nom", "none").map(({ source }) => source)).toEqual(["code", "hab"]);
});
