import { expect, test } from "vitest";
import type { Field } from "../../api/types/Field.ts";
import type { Event } from "../../api/types/Event.ts";
import { describe, ownWords } from "./changes.ts";

test("another person in charge is told by name", () => {
  const event: Event = {
    id: 1,
    operation_id: "",
    occurred_at: "",
    actor: "user:1",
    actor_name: "Zoé",
    connection: null,
    origin: null,
    origin_name: null,
    brought: null, of: null,
    merged_with: null,
    labels: null,
    sent: null,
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

test("a link and an e-mail are told with their properties", () => {
  const field = (id: string, schema_id: string, name: string): Field => ({
    id,
    schema_id,
    key: id,
    column_name: `x_${id}`,
    labels: { fr: name },
    type: "text",
    multiple: false,
    required: false,
    list: null,
    nested_schema_id: null, target: null, format: null, masked: false, visible_characters: 4, seen_by: [], needs_approval: false, approvers: [], accepts: null, max_size: null, formula: null, numbering: null, among_team: null, opens_record: false, tells_history: false, only_one: false, always_one: false, personal: false, searchable: false, norm: null, minimum: null, maximum: null, guard: null, search_guard: null,
    position: 0,
    archived_at: null,
  });
  const schema = (id: string, target: string, fields: Field[]) => ({
    id,
    target,
    name: id,
    fields,
    lists: [], norms: [],
    created_at: "",
    archived_at: null,
  });
  const name = (id: string) => `nom ${id}`;
  const words = {
    schemas: [
      schema("l", "contacts.links", [field("since", "l", "Arrivée")]),
      schema("e", "contacts.emails", [field("note", "e", "Note")]),
    ],
    fields: [],
    own: ownWords({ member: name }),
  };
  const told = (kind: string, table_name: string, before: object, after: object) =>
    describe(
      {
        id: 1,
        operation_id: "",
        occurred_at: "",
        actor: "user:1",
        actor_name: "Zoé",
        connection: null,
        origin: null,
        origin_name: null,
        brought: null, of: null,
        merged_with: null,
        labels: null,
        sent: null,
        kind,
        changes: [{ table_name, row_id: "", action: "update", before, after } as Event["changes"][number]],
      },
      words,
      { account: name, emails: name, phones: name },
    );
  const link = { account_id: "7", job_title: "Chef", x_since: null };
  const linked = (after: object) => told("contact.account_updated", "contacts.links", link, { ...link, ...after });
  expect(linked({ x_since: "Mai" })).toMatchObject({
    verb: "a modifié le lien avec un compte",
    details: ["nom 7", "Arrivée : vide → Mai"],
  });
  expect(linked({ job_title: "Juge" })).toMatchObject({
    verb: "a changé la fonction",
    details: ["nom 7, Fonction : Chef → Juge"],
  });
  const email = { kind: "work", value: "a@b.fr", x_note: "Oui" };
  const changed = told("contact.email_updated", "contacts.emails", email, { ...email, x_note: "Non" });
  expect(changed.details).toEqual(["a@b.fr, nom work", "Note : Oui → Non"]);
});
