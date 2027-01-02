import { expect, test } from "vitest";
import { type StepError, stepProblem, warningText } from "./incoming.ts";

const names = { table: "Lignes", field: () => "Quantité", record: "C-118" };
const told = (failure: StepError["failure"], row: number | null = null) =>
  stepProblem({ reason: "step", step: 2, table: "m_sales.order__lines", row, failure }, names).replaceAll(/\s/g, " ");

test("a failed step is told with its rank, its row and its reason", () => {
  expect(told({ why: "several" })).toBe("Étape 2 (Lignes) : la clé trouve plusieurs fiches.");
  expect(told({ why: "script", line: 3, column: 15 })).toBe(
    "Étape 2 (Lignes) : le script ne fonctionne pas, ligne 3, colonne 15.",
  );
  expect(told({ why: "refused", field: "quantity", refusal: { reason: "number_expected" } }, 3)).toMatch(
    /^Étape 2 \(Lignes\), élément 3 : champ « Quantité »\. ./,
  );
  expect(told({ why: "archived", object: "sales_order", id: "1" })).toContain("« C-118 » est archivée");
});

test("what a script says is told in its own words", () => {
  const check = { why: "check", message: "la quantité doit être positive", cut: false } as const;
  expect(told(check, 2)).toBe("Étape 2 (Lignes), élément 2 : la quantité doit être positive");
  expect(told({ ...check, cut: true })).toMatch(/positive… \(texte coupé\)$/);
  // Nothing was written, or the message was erased.
  expect(told({ ...check, message: null })).toBe("Étape 2 (Lignes) : une vérification du script a échoué.");
  const warning = { step: 1, table: "m_sales.order", row: null, message: "la date est dans le futur", cut: false };
  expect(warningText(warning, "Commande").replaceAll(/\s/g, " ")).toBe("Étape 1 (Commande) : la date est dans le futur");
});
