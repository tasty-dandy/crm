import { expect, test } from "vitest";
import type { PublicFormAsked } from "../api/types/PublicFormAsked.ts";
import { answersOf, campaignIn, languageFor, said } from "./answers.ts";
import { texts } from "./texts.ts";

const asked = (field: string, more: Partial<PublicFormAsked> = {}): PublicFormAsked => ({
  field,
  labels: { fr: field },
  help: null,
  type: "text",
  format: null,
  multiple: false,
  required: false,
  choices: [],
  ...more,
});

test("only what is answered is sent", () => {
  const questions = [
    asked("name"),
    asked("city"),
    asked("size", { type: "number" }),
    asked("budget", { type: "number" }),
    asked("news", { type: "boolean" }),
    asked("tags", { type: "choice", multiple: true }),
    asked("colors", { type: "choice", multiple: true }),
  ];
  const typed = {
    name: " Claire ",
    city: "  ",
    size: "1 234,5",
    budget: "beaucoup",
    news: false,
    tags: [],
    colors: ["red"],
    // Not asked any more.
    other: "x",
  };
  expect(answersOf(questions, typed)).toEqual({
    name: " Claire ",
    size: 1234.5,
    budget: "beaucoup",
    colors: ["red"],
  });
});

test("the visitor has their language if it is offered", () => {
  expect(languageFor(["fr", "en"], ["de-DE", "en-US"])).toBe("en");
  expect(languageFor(["fr", "en"], ["pt-BR"])).toBe("fr");
  expect(said({ fr: "Ville" }, "en", ["fr", "en"])).toBe("Ville");
  expect(said({ fr: "Ville", en: "City" }, "en", ["fr", "en"])).toBe("City");
});

test("a campaign is read in the address of the page, then in the one that shows it", () => {
  const alone = "https://crm.example/f/abc";
  const site = "https://www.example.com/contact?utm_source=news&utm_campaign=may";
  expect(campaignIn(alone, site)).toEqual(["news", null, "may"]);
  expect(campaignIn(alone, "")).toEqual([]);
});

test("every language has all the texts", () => {
  const names = Object.keys(texts.fr);
  for (const one of Object.values(texts)) expect(Object.keys(one)).toEqual(names);
});
