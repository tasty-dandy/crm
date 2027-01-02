import { beforeEach, expect, test } from "vitest";
import { ApiError } from "./error.ts";
import { refusedOnce, whyIn } from "./overrides.ts";

function refusal(method: string, path: string, may_override = true) {
  const error = new ApiError(409, "conflict", null, {
    reason: "refused_by_rules",
    action: "edit",
    rules: [],
    may_override,
  });
  error.call = { method, path };
  return error;
}

beforeEach(() => void whyIn("PUT", "/a"));

test("only the call that was refused goes on, and once", () => {
  const error = refusal("PUT", "/a");
  const seen: (string | undefined)[] = [];
  refusedOnce(error, {}, async () => {
    seen.push(whyIn("POST", "/a"), whyIn("PUT", "/b"), whyIn("PUT", "/a"), whyIn("PUT", "/a"));
  });
  expect(whyIn("PUT", "/a")).toBeUndefined();
  error.insist!("Accord du siège");
  expect(seen).toEqual([undefined, undefined, "Accord du siège", undefined]);
});

test("what comes after in the same change keeps what was said before", () => {
  const change = {};
  const first = refusal("PUT", "/a");
  refusedOnce(first, change, async () => undefined);
  first.insist!("un");
  const second = refusal("POST", "/b");
  const seen: (string | undefined)[] = [];
  refusedOnce(second, change, async () => void seen.push(whyIn("PUT", "/a"), whyIn("POST", "/b")));
  second.insist!("deux");
  expect(seen).toEqual(["un", "deux"]);
});

test("nobody goes on when the rules do not say so", () => {
  const error = refusal("PUT", "/a", false);
  refusedOnce(error, {}, async () => undefined);
  expect(error.insist).toBeNull();
  const other = new ApiError(409, "conflict");
  refusedOnce(other, {}, async () => undefined);
  expect(other.insist).toBeNull();
});
