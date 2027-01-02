import { expect, test } from "vitest";
import type { RecordToSettle } from "../../api/types/RecordToSettle.ts";
import { choicesOf, CREATE_ANYWAY, leftToChoose } from "./settling.ts";

const record = (action: string, ...candidates: string[]): RecordToSettle => ({
  action,
  object: { fr: "compte" },
  name: "Claire Morel",
  always_new: false,
  same: null,
  candidates: candidates.map((id) => ({ id, name: id, archived: false, same: false, fields: [] })),
});
const records = [record("account"), record("contact", "c1", "c2"), record("site", "s1")];

test("only what the CRM cannot tell is left to choose", () => {
  const left = (chosen: Record<string, string>) =>
    leftToChoose(records, chosen).map(({ action }) => action);
  expect(left({})).toEqual(["contact", "site"]);
  expect(left({ contact: "c2", site: CREATE_ANYWAY })).toEqual([]);
});

test("what is sent is what was chosen", () => {
  expect(choicesOf(records, { account: "gone", contact: "c2", site: CREATE_ANYWAY })).toEqual({
    contact: { use: "c2" },
    site: "create",
  });
});
