import { expect, test } from "vitest";
import { hereIn, openedFrom } from "./addresses.ts";

test("an address tells where it is opened from", () => {
  expect(openedFrom("objets/guards/nouveau", "objets/account")).toBe(
    "objets/guards/nouveau?retour=objets%2Faccount",
  );
  expect(openedFrom("objets/widgets/nouveau?module=sales", "comptes?tri=nom")).toBe(
    "objets/widgets/nouveau?module=sales&retour=comptes%3Ftri%3Dnom",
  );
  expect(openedFrom("objets/guards/nouveau", null)).toBe("objets/guards/nouveau");
});

test("where someone is stays inside the tenant", () => {
  expect(hereIn("/norelia/", "/norelia/objets/m_sales%3Adeal", "")).toBe("objets/m_sales%3Adeal");
  // Typed by hand.
  expect(hereIn("/norelia/", "/norelia/objets/m_sales:deal", "")).toBe("objets/m_sales%3Adeal");
  expect(hereIn("/", "/comptes", "?tri=nom&reprise=1")).toBe("comptes?tri=nom");
  expect(hereIn("/norelia/", "/autre/comptes", "")).toBeNull();
  expect(hereIn("/norelia/", "/norelia/", "")).toBeNull();
});
