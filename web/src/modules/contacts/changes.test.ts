import { expect, test } from "vitest";
import type { Event } from "../../api/types/Event.ts";
import { describe, ownWords } from "./changes.ts";

test("another person in charge is told by name", () => {
  const event: Event = {
    id: 1,
    operation_id: "",
    occurred_at: "",
    actor: "user:1",
    actor_name: "Zoé",
    origin: null,
    origin_name: null,
    kind: "contact.updated",
    changes: [
      {
        table_name: "contacts.contacts",
        row_id: "",
        action: "update",
        before: { last_name: "Diallo", assigned_user_id: null },
        after: { last_name: "Diallo", assigned_user_id: "7" },
      },
    ],
  };
  const name = (id: string) => `nom ${id}`;
  const words = { schemas: [], fields: [], own: ownWords({ member: name }) };
  const line = describe(event, words, { account: name, emails: name, phones: name });
  expect(line.details).toEqual(["Responsable : vide → nom 7"]);
});
