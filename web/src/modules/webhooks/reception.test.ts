import { describe, expect, test } from "vitest";
import type { WebhookReceptionInput } from "../../api/types/WebhookReceptionInput.ts";
import { draftOf, faultsOf, readIn, receptionOf, sameReception } from "./reception.ts";

const saved: WebhookReceptionInput = {
  method_source: "header",
  method_name: "X-Topic",
  proof: { kind: "api_key", header: "X-Api-Key", prefix: "" },
};

describe("the reception of a service", () => {
  test("is the usual one at first, and what was saved after", () => {
    expect(receptionOf(draftOf())).toMatchObject({
      method_source: "field",
      method_name: "_type",
      proof: { kind: "hmac", algorithm: "sha256", signed: "body", encoding: "hex" },
    });
    expect(receptionOf(draftOf(saved))).toEqual(saved);
  });

  test("changes only with what would be saved", () => {
    const draft = draftOf(saved);
    const other = { ...draft, hmac: { ...draft.hmac, header: "X-Other" } };
    expect(sameReception(draft, other)).toBe(true);
    expect(sameReception(draft, { ...other, kind: "hmac" })).toBe(false);
  });

  test("has no usual header for the method", () => {
    const header = readIn(draftOf(), "header");
    expect(header.method_name).toBe("");
    expect(readIn(header, "field").method_name).toBe("_type");
    expect(readIn(draftOf(saved), "field").method_name).toBe("X-Topic");
  });
});

test("what is not as the contract says is told by kind", () => {
  const faults = [
    { field: "numero", wrong: "missing" as const },
    { field: "total", wrong: "type" as const },
    { field: "date", wrong: "missing" as const },
    { field: "remise", wrong: "unknown" as const },
  ];
  expect(faultsOf({ reason: "off_contract", faults })).toEqual({
    missing: ["numero", "date"],
    type: ["total"],
    unknown: ["remise"],
    value: [],
  });
  const nothing = { missing: [], type: [], unknown: [], value: [] };
  expect(faultsOf({ reason: "method_missing" })).toEqual(nothing);
  expect(faultsOf(null)).toEqual(nothing);
});
