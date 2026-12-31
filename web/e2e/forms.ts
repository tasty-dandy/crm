/** A module with forms, in the copy of a company. */
import type { copiesOn } from "./norelia.ts";
import { information } from "./screens.ts";

type Norelia = Awaited<ReturnType<ReturnType<typeof copiesOn>["norelia"]>>;

const PLACES = [
  { key: "label", labels: { fr: "Étiquette" }, type: "text", required: true },
  { key: "value", labels: { fr: "Valeur" }, type: "number", required: true },
];
export const formOf = (key: string, name: string, code: string, rights: string[] = []) => ({
  module: "opportunities",
  key,
  labels: { fr: name },
  places: PLACES,
  rights,
  files: { [`${key}.ts`]: code },
});

/** A module in the copy, with an open batch, and accounts everywhere. */
export async function ready(all: Norelia) {
  const { claire, copy, production } = all;
  await claire(copy.id, "POST", "/environments/batch");
  await claire(copy.id, "POST", "/schemas/modules", {
    key: "opportunities",
    labels: { fr: "Opportunités" },
    descriptions: {},
    needs: ["base"],
  });
  const { id } = await claire<{ id: string }>(copy.id, "PUT", "/schemas/tables/accounts");
  const field = { key: "staff", labels: { fr: "Effectif" }, type: "number" };
  await claire(copy.id, "POST", `/schemas/${id}/fields`, field);
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Effectif" });
  const accounts = [
    ["Aciéries Durand", 312],
    ["Forges de l'Est", 120],
    ["Atelier Martin", 45],
  ] as const;
  const made: { id: string }[] = [];
  for (const [name, staff] of accounts) {
    // The others are in the group of the first one.
    const parent = made[0] && { parent_id: made[0].id };
    const account = { name, status: "customer", extended: { staff }, ...parent };
    made.push(await claire(copy.id, "POST", "/accounts", account));
  }
  const first = { name: "Aciéries Durand", status: "customer" };
  const { id: parent_id } = await claire<{ id: string }>(production.id, "POST", "/accounts", first);
  await claire(production.id, "POST", "/accounts", { ...first, name: "Forges du Nord", parent_id });
  await claire(copy.id, "POST", "/environments/batch");
  return made;
}

/** Puts a widget with this form on the page of the accounts. */
export async function place({ claire, copy }: Norelia, component: string, name: string) {
  const definition = {
    places: { label: information("name"), value: information("extended.staff") },
  };
  const { key } = await claire<{ key: string }>(copy.id, "POST", "/widgets", {
    labels: { fr: name },
    component: `m_opportunities:${component}`,
    object: "account",
    definition,
  });
  return key;
}
