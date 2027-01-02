import { describe, expect, it } from "vitest";
import type { GuardInformation } from "../../api/types/GuardInformation.ts";
import type { Known } from "../guards/definition.ts";
import { canChange, changeDraft, changeOf, changeParts, changeText } from "./change.ts";

const information = (
  key: string,
  fr: string,
  kind: GuardInformation["kind"],
  more: Partial<GuardInformation> = {},
): GuardInformation => ({
  key,
  labels: { fr },
  kind,
  comparisons: ["is"],
  list: null,
  choices: [],
  archived: false,
  ...more,
});
const values: Known = {
  types: [
    {
      object: "account",
      is_event: false,
      is_row: false,
      one: { fr: "Compte" },
      many: { fr: "Comptes" },
      read: "accounts.read",
      relations: [],
      information: [
        information("status", "Statut", "choice", {
          choices: [
            { key: "prospect", labels: { fr: "Prospect" } },
            { key: "customer", labels: { fr: "Client" } },
          ],
        }),
        information("extended.size", "Effectif", "number"),
        information("extended.key_account", "Grand compte", "boolean"),
        information("extended.tags", "Étiquettes", "list", {
          list: "tags",
          comparisons: ["contains", "not_contains"],
        }),
        information("assigned_user_id", "Responsable", "person"),
        information("extended.lines", "Lignes", "rows"),
        information("extended.old", "Ancien", "text", { archived: true }),
      ],
    },
  ],
  lists: [],
  countries: [],
};
const text = (field: string, from: unknown = null, to: unknown = null) =>
  changeText(values, "account", changeDraft({ field, from, to } as never));

describe("a change that a workflow waits for", () => {
  it("is told in words", () => {
    expect(text("status", "prospect", "customer")).toBe("Statut passe de Prospect à Client");
    expect(text("status", null, "customer")).toBe("Statut devient Client");
    expect(text("status", "prospect")).toBe("Statut n'est plus Prospect");
    expect(text("status")).toBe("Statut change");
    expect(text("extended.key_account", null, true)).toBe("Grand compte devient Oui");
    expect(text("extended.tags", null, "urgent")).toBe("Étiquettes reçoit urgent");
    // Someone removed it meanwhile.
    expect(text("extended.gone")).toBe("extended.gone change");
  });

  it("asks for a field, then for its values", () => {
    const [field, ...none] = changeParts(values, "account", null);
    expect(none).toEqual([]);
    expect(field!.choices.map(({ value }) => value)).toEqual([
      "status",
      "extended.size",
      "extended.key_account",
      "extended.tags",
      "assigned_user_id",
    ]);
    const size = field!.after("extended.size")!;
    const parts = changeParts(values, "account", size);
    expect(parts.map(({ key, type }) => [key, type])).toEqual([
      ["field", "choice"],
      ["from", "number"],
      ["to", "number"],
    ]);
    expect(changeOf(parts[2]!.after("12.5")!)).toEqual({
      field: "extended.size",
      from: null,
      to: 12.5,
    });
    const yes = changeParts(values, "account", field!.after("extended.key_account"));
    expect(changeOf(yes[1]!.after("false")!).from).toBe(false);
    // Nobody is chosen: only that it changes.
    expect(changeParts(values, "account", field!.after("assigned_user_id"))).toHaveLength(1);
    expect(field!.after("")).toBeNull();
  });

  it("is only of the record itself", () => {
    expect(canChange("account.updated", "account")).toBe(true);
    expect(canChange("contact.updated", "account")).toBe(false);
    expect(canChange("account.created", "account")).toBe(false);
  });
});
