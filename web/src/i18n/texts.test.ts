import { afterEach, expect, test } from "vitest";
import { ApiError } from "../api/error.ts";
import { CULTURES } from "../api/types/catalogue.ts";
import { load, t } from "./index.ts";
import { messageOf, problemOf } from "./messages.ts";
import { named, tableName } from "./names.ts";
import { cultureName, languageName, plural } from "./words.ts";

afterEach(() => load("fr-FR"));

test("a refusal is told in the language of the screens", async () => {
  const refused = new ApiError(409, "conflict", "labels.fr", {
    reason: "value_exists",
    name: "Dépôt",
    archived: true,
  });
  expect(messageOf(refused)).toBe(
    "« Dépôt » existe déjà dans cette liste. Cette valeur est archivée : restaurez-la.",
  );
  expect(problemOf(refused, "labels.fr")).toBe(messageOf(refused));
  expect(problemOf(refused, "labels.en")).toBeNull();
  await load("en-GB");
  expect(messageOf(refused)).toBe(
    "“Dépôt” already exists in this list. This value is archived: restore it.",
  );
  expect(messageOf(new Error("a bug"))).toBe("Something unexpected went wrong.");
});

test("a format is told with an example, in every language", async () => {
  const refused = (details: object) =>
    messageOf(
      new ApiError(422, "invalid", "registration_number", {
        reason: "off_format",
        country: "BE",
        kind: "registration_number",
        fault: "form",
        kept: false,
        example: "0400.123.416",
        ...details,
      }),
    );
  expect(refused({ country: "FR", example: "732 829 320" })).toBe(
    "Un SIREN a 9 chiffres. Exemple : 732 829 320.",
  );
  expect(refused({ kept: true })).toBe(
    "Un numéro d'entreprise belge a 10 chiffres et commence par 0 ou 1. Exemple : 0400.123.416. Corrigez-le ou videz-le.",
  );
  expect(refused({ fault: "check_digit" })).toMatch(/^Une erreur de saisie.* Exemple : 0400\.123\.416\.$/);
  for (const [culture, text] of [
    ["en-GB", "A Belgian enterprise number has 10 digits and starts with 0 or 1. Example: 0400.123.416."],
    ["es-ES", "Un número de empresa belga tiene 10 cifras y empieza por 0 o 1. Ejemplo: 0400.123.416."],
    ["de-DE", "Eine belgische Unternehmensnummer hat 10 Ziffern und beginnt mit 0 oder 1. Beispiel: 0400.123.416."],
    ["it-IT", "Un numero d'impresa belga ha 10 cifre e inizia con 0 o 1. Esempio: 0400.123.416."],
  ] as const) {
    await load(culture);
    expect(refused({})).toBe(text);
  }
});

test("a reason this page does not know is still told", () => {
  const reason = { reason: "invented_since" } as unknown as ApiError["reason"];
  expect(messageOf(new ApiError(422, "invalid", null, reason))).toBe("Cette valeur est refusée.");
});

test("a name without translation is shown in the language of the tenant", async () => {
  await load("de-DE", "en-GB");
  expect(named({ en: "Size", de: "Größe" })).toBe("Größe");
  expect(named({ en: "Size", fr: "Effectif" })).toBe("Size");
  // The tenant changed of language since.
  expect(named({ fr: "Effectif" })).toBe("Effectif");
  expect(tableName("accounts")).toBe("Firmen");
});

test("counts follow the rules of the language", async () => {
  expect(plural(0, "compte", "comptes")).toBe("0 compte");
  await load("en-GB");
  expect(plural(0, "account", "accounts")).toBe("0 accounts");
});

test("languages are named in their own language", () => {
  expect(cultureName("fr-FR")).toBe("Français (France)");
  expect(cultureName("en-GB")).toBe("English (United Kingdom)");
  expect(new Set(CULTURES.map(cultureName)).size).toBe(CULTURES.length);
  expect(languageName("en")).toBe("anglais");
});

test("texts that lead to the menu « Modules » name it as it is", async () => {
  for (const culture of ["fr-FR", "en-GB", "es-ES", "de-DE", "it-IT"] as const) {
    await load(culture);
    expect(t.accounts.industries.noneYet, culture).toContain(t.objects.title);
    expect(t.objects.title, culture).toMatch(/^M[oó]dul/);
  }
});
