import { expect, test } from "vitest";
import { approvalToSend, approvalValues, changedApproval, NO_APPROVAL, sameApproval } from "./approval.ts";

test("the roles that can accept are ticked one by one", () => {
  const first = { ...NO_APPROVAL, ...changedApproval(NO_APPROVAL, "approvers.a", true) };
  const both = { ...first, ...changedApproval(first, "approvers.b", true) };
  expect(both.approvers).toEqual(["a", "b"]);
  expect(approvalValues(both)).toMatchObject({ "approvers.a": true, "approvers.b": true });
  expect(changedApproval(both, "approvers.a", false)).toEqual({ approvers: ["b"] });
  expect(sameApproval(both, { ...both, approvers: ["b", "a"] })).toBe(true);
});

test("what becomes of the changes is asked again when the field needs someone again", () => {
  const settled = { ...NO_APPROVAL, ...changedApproval(NO_APPROVAL, "waiting_changes", "accept") };
  expect(settled.waiting_changes).toBe("accept");
  expect(changedApproval(settled, "needs_approval", true)).toEqual({
    needs_approval: true,
    waiting_changes: undefined,
  });
});

test("it is not about another property, nor for a group", () => {
  expect(changedApproval(NO_APPROVAL, "required", true)).toBeNull();
  const needed = { needs_approval: true, approvers: [] };
  expect(approvalToSend("object", needed).needs_approval).toBe(false);
  expect(approvalToSend("text", needed).needs_approval).toBe(true);
});
