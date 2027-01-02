import { expect, test } from "vitest";
import type { FillProposal } from "../../api/types/FillProposal.ts";
import type { FillView } from "../../api/types/FillView.ts";
import { isUnsure, knows, sameAs, searched } from "./checking.ts";

const found = (fields: Record<string, unknown>): FillProposal => ({
  title: "",
  fields: { line1: "12 Rue de l'Église", postal_code: "75015", city: "Paris", is_verified: true, ...fields },
  extended: {},
});

test("the street is looked for with its town", () => {
  expect(searched({ line1: " 12 rue ", postal_code: "", city: "" })).toBe("12 rue");
  expect(searched({ line1: "12 rue", postal_code: "75015", city: " Paris" })).toBe("12 rue 75015 Paris");
  expect(searched({ line1: " ", postal_code: "75015", city: "Paris" })).toBe("");
});

test("an address is the same whatever its case, its accents and its punctuation", () => {
  const written = { line1: "12, RUE DE L EGLISE", postal_code: "", city: "paris" };
  const right = found({});
  expect(sameAs(written, [found({ line1: "14 Rue de l'Église" }), right])).toBe(right);
  expect(sameAs({ ...written, postal_code: "75016" }, [right])).toBeUndefined();
  expect(sameAs({ ...written, city: "" }, [right])).toBeUndefined();
});

test("a street without its number is never the same", () => {
  const unsure = found({ is_verified: false });
  expect(isUnsure(unsure)).toBe(true);
  expect(sameAs({ line1: "12 rue de l'eglise", postal_code: "", city: "Paris" }, [unsure])).toBeUndefined();
  // A service that says nothing of it is sure.
  expect(isUnsure(found({ is_verified: undefined }))).toBe(false);
});

test("a service may only know some countries", () => {
  const fill = (countries: string[]) => ({ countries }) as FillView;
  expect(knows(undefined, "FR")).toBe(false);
  expect(knows(fill(["FR"]), "FR")).toBe(true);
  expect(knows(fill(["FR"]), "BE")).toBe(false);
  expect(knows(fill([]), "BE")).toBe(true);
});
