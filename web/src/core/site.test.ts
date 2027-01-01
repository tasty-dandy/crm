import { expect, test } from "vitest";
import { aroundSlug, placeOf, tenantOrigin } from "./site.ts";

const site = { id: "1", host: "yoops.org", general: "https://crm.yoops.org", sends_emails: false };
const at = (origin: string) => placeOf(site, new URL(origin)).slug;

test("the address tells the tenant", () => {
  expect(at("https://norelia.yoops.org")).toBe("norelia");
  expect(at("https://crm.yoops.org")).toBeNull();
  expect(at("https://yoops.org")).toBeNull();
  expect(at("https://a.b.yoops.org")).toBeNull();
  expect(at("https://norelia.autre.org")).toBeNull();
  expect(placeOf({ ...site, host: null }, new URL("https://norelia.yoops.org")).slug).toBeNull();
});

test("a tenant keeps the scheme and port of the general address", () => {
  expect(tenantOrigin(site, "norelia")).toBe("https://norelia.yoops.org");
  const local = { ...site, host: "localhost", general: "http://127.0.0.1:3000" };
  expect(tenantOrigin(local, "norelia")).toBe("http://norelia.localhost:3000");
  expect(tenantOrigin({ ...site, host: null }, "norelia")).toBeNull();
});

test("the address is shown around the short name", () => {
  expect(aroundSlug(site)).toEqual({ before: "", after: ".yoops.org" });
  expect(aroundSlug({ ...site, host: null })).toEqual({ before: "crm.yoops.org/", after: "" });
});
