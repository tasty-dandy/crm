import { expect, test } from "vitest";
import { pathTo, type Place, placeOf } from "./place.ts";

const MAIN = "accounts.accounts";

test("every place has its address", () => {
  const places: Place[] = [
    { kind: "table", table: "accounts.addresses" },
    { kind: "field", table: MAIN, field: "name" },
    { kind: "newField", table: MAIN, group: null },
    { kind: "newField", table: MAIN, group: "1" },
    { kind: "rule", table: MAIN, rule: "3" },
    { kind: "newRule", table: MAIN },
    { kind: "value", table: "accounts.industries", value: "2" },
    { kind: "newValue", table: "accounts.industries", parent: null },
    { kind: "newValue", table: "accounts.industries", parent: "2" },
    { kind: "link", link: "accounts.accounts.industry" },
    { kind: "norm", norm: "contract_number" },
    { kind: "newNorm" },
    { kind: "refusal", refusal: "5" },
    { kind: "newRefusal" },
    { kind: "newTable" },
    { kind: "newSpecialization" },
    { kind: "newRowSpecialization", table: "accounts.addresses" },
    { kind: "newList" },
    { kind: "references" },
    { kind: "reference", reference: "3" },
    { kind: "newReference" },
  ];
  const paths = places.map((place) => pathTo("account", place));
  expect(new Set(paths).size).toBe(places.length);
  expect(paths.map((path) => placeOf(path.replace("objets/account", ""), MAIN))).toEqual(places);
});

test("the address of an object shows its table", () => {
  expect(pathTo("account")).toBe("objets/account");
  expect(placeOf("", MAIN)).toEqual({ kind: "table", table: MAIN });
});

test("other addresses lead nowhere", () => {
  for (const rest of ["autre", "tables", "tables/a/champs", "tables/a/regles", "tables/a/regles/1/x", "tables/a/valeurs/1/x", "liaisons", "refus", "refus/a/b", "nouveau-refus/a", "normes", "normes/a/b", "nouvelle-norme/a", "nouvelle-table/a", "nouvelle-specialisation/a", "nouvelle-liste/a", "donnees/a/b", "nouvelle-donnee/a"]) {
    expect(placeOf(rest, MAIN)).toBeNull();
  }
});
