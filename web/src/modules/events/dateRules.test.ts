import { beforeAll, expect, test } from "vitest";
import type { DateObject } from "../../api/types/DateObject.ts";
import type { Departure } from "../../api/types/Departure.ts";
import { load } from "../../i18n/index.ts";
import {
  fillChoices,
  fillFrom,
  fillKey,
  leavesAt,
  movedTo,
  newRule,
  placeChoices,
  placeFrom,
  placeKey,
  ruleText,
  whyText,
  withCurrent,
} from "./dateRules.ts";

beforeAll(() => load("fr-FR"));

const contract: DateObject = {
  object: "m_contracts:contract",
  one: { fr: "contrat" },
  dates: [{ key: "extended.ends_on", labels: { fr: "Date de fin" } }],
  places: [
    { object: "account", link: "extended.customer", link_labels: { fr: "Client" }, one: { fr: "Compte" } },
    { object: "account", link: "extended.payer", link_labels: { fr: "Payeur" }, one: { fr: "Compte" } },
  ],
  sources: [
    { key: "record.extended.amount", from: { fr: "contrat" }, labels: { fr: "Montant" }, suits: ["amount"] },
    { key: "record.fields.name", from: { fr: "contrat" }, labels: { fr: "Nom" }, suits: ["label"] },
  ],
};
const without: DateObject = { ...contract, object: "contact", dates: [], places: [], sources: [] };
const labels = { fr: "Date de fin" };

test("a rule is told in a few words", () => {
  const rule = (amount: number, unit: "day" | "week" | "month", side: "before" | "after") =>
    ruleText({ amount, unit, side, labels });
  expect(rule(30, "day", "before")).toBe("30 jours avant Date de fin");
  expect(rule(1, "week", "after")).toBe("1 semaine après Date de fin");
  expect(rule(2, "month", "after")).toBe("2 mois après Date de fin");
  expect(rule(0, "day", "before")).toBe("Le jour de « Date de fin »");
});

test("a new one is about the first records that have a date", () => {
  expect(newRule([without, contract])).toMatchObject({
    object: "m_contracts:contract",
    field: "extended.ends_on",
    at: "08:00",
    when_past: "nothing",
    timezone: null,
  });
  expect(newRule([without]).object).toBe("");
});

test("another object only keeps what never changes", () => {
  const draft = {
    ...newRule([contract]),
    guard: "big",
    timezone: { object: "account", link: "extended.customer" },
    values: {
      amount: fillFrom("record.extended.amount")!,
      label: { mode: "constant" as const, value: "Relance" },
    },
  };
  expect(movedTo(draft, without)).toMatchObject({ object: "contact", field: "", guard: null, timezone: null });
  expect(movedTo(draft, contract).values).toEqual({ label: draft.values.label });
});

test("the time zone of an account says by which link", () => {
  const choices = placeChoices(contract, "Europe/Paris");
  expect(choices.map(({ label }) => label)).toEqual([
    "Celui de l'entreprise (Paris)",
    "Celui de : Compte (Client)",
    "Celui de : Compte (Payeur)",
  ]);
  const payer = placeFrom(contract, choices[2]!.value);
  expect(payer).toEqual({ object: "account", link: "extended.payer" });
  expect(placeKey(payer)).toBe(choices[2]!.value);
  expect(placeFrom(contract, "")).toBeNull();
  expect(placeChoices(without, "Indian/Reunion")).toHaveLength(1);
});

test("a field is only offered what suits it", () => {
  const labels = (field: string) => fillChoices(contract, field).map(({ label }) => label);
  expect(labels("amount")).toEqual(["Laisser vide", "Toujours la même valeur", "Contrat › Montant"]);
  expect(labels("nothing")).toHaveLength(2);
  for (const key of ["", "constant", "record.extended.amount"]) {
    expect(fillKey(fillFrom(key) ?? undefined)).toBe(key);
  }
  expect(withCurrent(fillChoices(contract, "amount"), "record.extended.old").at(-1)).toMatchObject({
    withdrawn: true,
  });
});

test("a departure says why it leaves then, or does not", () => {
  const now = new Date("2027-01-10T12:00:00");
  const departure: Departure = {
    id: "1",
    name: "Contrat 42",
    day: "2027-03-31",
    state: "planned",
    leaves: "2027-03-01T08:00:00",
    timezone: "Europe/Paris",
    typed: true,
    reason: null,
    moved_at: null,
  };
  const why = (changes: Partial<Departure>) =>
    whyText(
      { ...departure, ...changes },
      { amount: 30, unit: "day", side: "before" },
      "Encore actif",
      now,
    );
  expect(leavesAt(departure)).toBe("01/03/2027 à 08:00");
  expect(why({})).toBe("30 jours avant");
  expect(why({ moved_at: "2027-01-09T09:00:00" })).toBe("30 jours avant, date modifiée hier");
  expect(why({ moved_at: "2027-01-10T09:00:00" })).toBe("30 jours avant, date modifiée aujourd'hui");
  expect(why({ moved_at: "2027-01-02T09:00:00" })).toBe("30 jours avant, date modifiée le 02/01/2027");
  expect(why({ state: "past" })).toBe("Le 01/03/2027 à 08:00 était déjà passé à la saisie");
  expect(why({ state: "past", typed: false })).toBe("Le 01/03/2027 à 08:00 était déjà passé");
  expect(why({ state: "unmet" })).toBe("« Encore actif » n'était plus vrai au moment du départ");
  expect(why({ state: "refused", reason: { reason: "required" } })).toMatch(
    /^L'évènement a refusé ces valeurs\. ./,
  );
});
