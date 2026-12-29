import { expect, test } from "vitest";
import { ApiError } from "../api/error.ts";
import { domainsOf, failureIn, issuerOf, outcomeOf, readIssuer } from "./providers.ts";

test("the kind of a service is read from its address", () => {
  for (const [kind, typed] of [
    ["microsoft", "91d7e0aa-24c6-4b3b-a5f8-0e6b7c1d2f34"],
    ["google", ""],
    ["other", "https://id.norelia.fr/realms/norelia"],
  ] as const) {
    expect(readIssuer(issuerOf(kind, ` ${typed} `))).toEqual({ kind, typed });
  }
});

test("domains can be pasted together", () => {
  expect(domainsOf(" @norelia.fr, norelia.com;norelia.eu\n")).toEqual([
    "@norelia.fr",
    "norelia.com",
    "norelia.eu",
  ]);
  expect(domainsOf(" ")).toEqual([]);
});

test("a failure survives the history of the browser", () => {
  const error = new ApiError(422, "invalid", "client_secret", { reason: "secret_refused" });
  const kept = failureIn(structuredClone(outcomeOf(error)));
  expect(kept).toBeInstanceOf(ApiError);
  expect(kept).toMatchObject({ status: 422, field: "client_secret", reason: { reason: "secret_refused" } });
  expect(failureIn(null)).toBeNull();
});
