/** The workflow « Installation » of the accounts, in the module « Ventes » of a copy. */
import type { copiesOn } from "./norelia.ts";

export type Norelia = Awaited<ReturnType<ReturnType<typeof copiesOn>["norelia"]>>;

const labels = (fr: string) => ({ fr });

/** The module, a field of the accounts and a guard on each. */
export async function sales({ claire, copy }: Norelia) {
  await claire(copy.id, "POST", "/environments/batch");
  const module = { key: "sales", labels: labels("Ventes"), descriptions: {}, needs: ["base"] };
  await claire(copy.id, "POST", "/schemas/modules", module);
  const schema = await claire<{ id: string }>(copy.id, "PUT", "/schemas/tables/accounts");
  const field = { key: "headcount", type: "number", labels: labels("Effectif") };
  await claire(copy.id, "POST", `/schemas/${schema.id}/fields`, field);
  for (const [name, field, is, value] of [
    ["Client", "status", "is", "customer"],
    ["Grand compte", "extended.headcount", "above", 100],
  ]) {
    const definition = { matching: "all", conditions: [{ type: "field", field, is, value }] };
    const guard = { labels: labels(String(name)), object: "account", definition };
    await claire(copy.id, "POST", "/guards", guard);
  }
}

/** From « À préparer » to « Clôturé », on the accounts that become customers. */
export const INSTALLATION = {
  key: "installation",
  labels: labels("Installation"),
  object: "account",
  definition: {
    multiple: false,
    starts: [
      { event: "account.created", guard: "client" },
      { event: "account.updated", guard: "client" },
    ],
    steps: [
      {
        key: "ready",
        labels: labels("À préparer"),
        fields: ["extended.headcount"],
        transitions: [{ button: { labels: labels("Lancer") }, to: "running" }],
      },
      {
        key: "running",
        labels: labels("En cours"),
        fields: ["extended.headcount"],
        transitions: [
          {
            button: { labels: labels("Clôturer"), confirm: true },
            guard: "grand_compte",
            otherwise: labels("Il faut plus de 100 personnes."),
            to: "closed",
          },
        ],
      },
      { key: "closed", labels: labels("Clôturé"), fields: [], transitions: [] },
    ],
  },
};

export const account = (name: string, status = "customer", headcount: number | null = null) => ({
  name,
  status,
  extended: headcount === null ? {} : { headcount },
});
