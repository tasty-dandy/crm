import { expect, test } from "vitest";
import { addressFrom, originOf } from "./linked.ts";

const back = "comptes/0190?onglet=tickets";
const read = (query: Record<string, string>) => originOf(new URLSearchParams(query));

test("the page that makes a record knows what to link it to, and where to go back", () => {
  const link = { field: "account", record: "0190-ab" };
  const [page, query] = addressFrom("fiches/support/ticket/nouveau", { back, link }).split(/\?(.*)/);
  expect(page).toBe("fiches/support/ticket/nouveau");
  expect(originOf(new URLSearchParams(query))).toEqual({ back, link });
});

test("a page that shows no record only tells where to go back", () => {
  const [, query] = addressFrom("nouveau", { back, link: null }).split(/\?(.*)/);
  expect(originOf(new URLSearchParams(query))).toEqual({ back, link: null });
});

test("an address made by someone else leads nowhere else", () => {
  expect(read({})).toBeNull();
  expect(read({ retour: "https://example.com" })).toBeNull();
  expect(read({ retour: "//example.com" })).toBeNull();
  expect(read({ retour: back, lien: "account", fiche: "../users" })).toEqual({ back, link: null });
});
