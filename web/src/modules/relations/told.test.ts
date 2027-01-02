import { expect, test } from "vitest";
import type { Event } from "../../api/types/Event.ts";
import { relationLine } from "./told.ts";

const row = {
  type_id: "brought",
  source_object: "account",
  source_id: "durand",
  target_object: "contact",
  target_id: "ada",
};

const event = (kind: string, action: string): Event => ({
  id: 1,
  operation_id: "1",
  occurred_at: "2027-01-01T00:00:00Z",
  actor: "user:1",
  actor_name: "Claire",
  connection: null,
  origin: null,
  origin_name: null,
  brought: null, of: null,
  merged_with: null,
  kind,
  labels: null,
  sent: null,
  changes: [
    {
      table_name: "relations.relations",
      row_id: "1",
      action,
      before: action === "DELETE" ? row : null,
      after: action === "DELETE" ? null : row,
    },
  ],
});

const types = [{ id: "brought", labels: { fr: "Apporté par" }, inverse: { fr: "A apporté" } }];
const objectOf = (object: string) => ({ target: `${object}s`, name: object });

test("each record tells it its own way, with the other one", () => {
  const added = event("relation.created", "INSERT");
  const from = relationLine(added, "durand", types, objectOf)!;
  expect(from.verb).toContain("Apporté par");
  expect(from.records).toEqual([{ target: "contacts", id: "ada", object: "contact" }]);
  const to = relationLine(added, "ada", types, objectOf)!;
  expect(to.verb).toContain("A apporté");
  expect(to.records).toEqual([{ target: "accounts", id: "durand", object: "account" }]);
});

test("one that was removed is still told, even without its type", () => {
  const removed = event("relation.deleted", "DELETE");
  expect(relationLine(removed, "ada", [], objectOf)?.records?.[0]?.id).toBe("durand");
});

test("the rest is told elsewhere", () => {
  expect(relationLine(event("account.updated", "UPDATE"), "ada", types, objectOf)).toBeNull();
});
