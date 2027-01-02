import { expect, test } from "vitest";
import type { LegalPublisher } from "../api/types/LegalPublisher.ts";
import { blocksOf, missingIn, piecesOf } from "./legalTexts.ts";

const publisher: LegalPublisher = {
  company: "Norélia {host}",
  address: null,
  registration: null,
  director: null,
  contact: null,
  host: null,
  host_address: null,
  data_country: null,
  jurisdiction: null,
};

test("a text is made of titles and paragraphs", () => {
  expect(blocksOf("# 1. Objet\nUne ligne\n- deux\n\n\nAutre <b>texte</b>\n## Titre")).toEqual([
    { title: true, text: "1. Objet" },
    { title: false, text: "Une ligne\n- deux" },
    { title: false, text: "Autre <b>texte</b>" },
    { title: true, text: "Titre" },
  ]);
});

test("what is filled in is placed once, and what is not is told", () => {
  const text = "{company}, chez {host}. {toString} {Autre} {host}";
  expect(piecesOf(text, publisher)).toEqual([
    "Norélia {host}",
    ", chez ",
    { missing: "host" },
    ". {toString} {Autre} ",
    { missing: "host" },
  ]);
  expect(missingIn(text, publisher)).toEqual(["host"]);
});
